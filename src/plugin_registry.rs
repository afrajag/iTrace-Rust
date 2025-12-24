use std::sync::{Mutex, OnceLock};

use crate::core::accel::{BoundingIntervalHierarchy, KDTree, NullAccelerator, UniformGrid};
use crate::core::bucket::create_bucket_order;
use crate::core::{AccelerationStructure, AmbientOcclusionGIEngine, Background, BanchoffSurface, BlackmanHarrisFilter, BoxFilter, BoxShape, BucketOrder, BumpModifier, CatmullRomFilter, CausticPhotonMapInterface, ColumnBucketOrder, ConstantShader, CornellBox, CubicBSplineFilter, CylinderShape, DiagonalBucketOrder, DiffuseShader, DirectionalSpotlight, FakeGIEngine, Filter, GIEngine, GaussianFilter, GlassShader, GlobalPhotonMapInterface, Hair, HilbertBucketOrder, IBLLight, IDShader, ImageSampler, InstantGI, IrradianceCacheGIEngine, JuliaFractal, LanczosFilter, LightSource, MirrorShader, MitchellFilter, Modifier, NormalMapModifier, NullSampler, NormalShader, ParticleSurface, PathTracingGIEngine, PhongShader, PinholeLens, PlaneShape, PointLight, PrimIDShader, PrimitiveList, QuadMesh, QuickGrayShader, RandomBucketOrder, RowBucketOrder, SceneParser, Shader, ShinyDiffuseShader, SimpleShader, SincFilter, SphereLight, SphereShape, SpiralBucketOrder, SunSkyLight, Tesselatable, TexturedAmbientOcclusionShader, TexturedDiffuseShader, TexturedPhongShader, TexturedShinyDiffuseShader, TexturedWardShader, ThinLens, Torus, TriangleFilter, TriangleMesh, TriangleMeshLight, UberShader, UVShader};
use crate::core::shader::{AnisotropicWardShader, ViewCausticsShader, ViewGlobalPhotonsShader, ViewIrradianceShader};
use crate::core::renderer::{BucketRenderer, MultipassRenderer, ProgressiveRenderer, SimpleRenderer};
use crate::core::photonmap::{CausticPhotonMap, GlobalPhotonMap, GridPhotonMap};
use crate::core::{CameraLens};
use crate::image::{BitmapReader, BitmapWriter, HdrBitmapIO, JpegBitmapIO, PngBitmapIO, TgaBitmapIO};
use crate::parser::{ItrParser, Ra2Parser, Ra3Parser, ShaveRibParser, TriParser};
use crate::system::{Module, UI};
use crate::util::Plugins;

/// Central registry for all extensible plugin categories.
pub struct PluginRegistry;

impl PluginRegistry {
    pub fn primitive_plugins() -> &'static Mutex<Plugins<dyn PrimitiveList>> {
        static REG: OnceLock<Mutex<Plugins<dyn PrimitiveList>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn PrimitiveList> = Plugins::new();
            plugins.register_plugin("triangle_mesh", || Box::new(TriangleMesh::default()));
            plugins.register_plugin("trianglemesh", || Box::new(TriangleMesh::default())); // legacy alias
            plugins.register_plugin("hair", || Box::new(Hair::default()));
            plugins.register_plugin("sphereflake", || Box::new(crate::core::primitive::SphereFlake::default()));
            plugins.register_plugin("cornell_box", || Box::new(CornellBox::default()));
            plugins.register_plugin("cornellbox", || Box::new(CornellBox::default()));
            plugins.register_plugin("background", || Box::new(Background::default()));
            plugins.register_plugin("banchoff", || Box::new(BanchoffSurface::default()));
            plugins.register_plugin("particle_surface", || Box::new(ParticleSurface::default()));
            plugins.register_plugin("julia", || Box::new(JuliaFractal::default()));
            plugins.register_plugin("torus", || Box::new(Torus::default()));
            plugins.register_plugin("quadmesh", || Box::new(QuadMesh::default()));
            Mutex::new(plugins)
        })
    }

    pub fn tesselatable_plugins() -> &'static Mutex<Plugins<dyn Tesselatable>> {
        static REG: OnceLock<Mutex<Plugins<dyn Tesselatable>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn Tesselatable> = Plugins::new();
            plugins.register_plugin("box", || Box::new(BoxShape::default()));
            plugins.register_plugin("plane", || Box::new(PlaneShape::default()));
            plugins.register_plugin("sphere", || Box::new(SphereShape::default()));
            // Disambiguation alias: there is also a light plugin named "sphere".
            // Use this name in .itr scenes when you want a sphere *geometry*.
            plugins.register_plugin("geo_sphere", || Box::new(SphereShape::default()));
            plugins.register_plugin("cylinder", || Box::new(CylinderShape::default()));
            plugins.register_plugin("bezier_mesh", || Box::new(crate::core::BezierMesh::default()));
            plugins.register_plugin("file", || Box::new(crate::core::FileMesh::default()));
            plugins.register_plugin("file_mesh", || Box::new(crate::core::FileMesh::default()));
            plugins.register_plugin("teapot", || Box::new(crate::core::Teapot::default()));
            plugins.register_plugin("gumbo", || Box::new(crate::core::Gumbo::default()));
            Mutex::new(plugins)
        })
    }

    pub fn shader_plugins() -> &'static Mutex<Plugins<dyn Shader>> {
        static REG: OnceLock<Mutex<Plugins<dyn Shader>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn Shader> = Plugins::new();
            plugins.register_plugin("ambient_occlusion", || Box::new(crate::core::shader::AmbientOcclusionShader::default()));
            plugins.register_plugin("ambocc", || Box::new(crate::core::shader::AmbientOcclusionShader::default()));
            plugins.register_plugin("amb-occ", || Box::new(crate::core::shader::AmbientOcclusionShader::default()));
            plugins.register_plugin("constant", || Box::new(ConstantShader::default()));
            plugins.register_plugin("diffuse", || Box::new(DiffuseShader::default()));
            plugins.register_plugin("glass", || Box::new(GlassShader::default()));
            plugins.register_plugin("mirror", || Box::new(MirrorShader::default()));
            plugins.register_plugin("phong", || Box::new(PhongShader::default()));
            plugins.register_plugin("shiny_diffuse", || Box::new(ShinyDiffuseShader::default()));
            plugins.register_plugin("shiny", || Box::new(ShinyDiffuseShader::default())); // alias
            plugins.register_plugin("uber", || Box::new(UberShader::default()));
            plugins.register_plugin("ward", || Box::new(AnisotropicWardShader::default()));
            plugins.register_plugin("wireframe", || Box::new(crate::core::shader::WireframeShader::default()));

            // textured shaders
            plugins.register_plugin("textured_ambient_occlusion", || Box::new(TexturedAmbientOcclusionShader::default()));
            plugins.register_plugin("textured_diffuse", || Box::new(TexturedDiffuseShader::default()));
            plugins.register_plugin("textured_phong", || Box::new(TexturedPhongShader::default()));
            plugins.register_plugin("textured_shiny_diffuse", || Box::new(TexturedShinyDiffuseShader::default()));
            plugins.register_plugin("textured_ward", || Box::new(TexturedWardShader::default()));

            // preview shaders
            plugins.register_plugin("quick_gray", || Box::new(QuickGrayShader::default()));
            plugins.register_plugin("simple", || Box::new(SimpleShader::default()));
            plugins.register_plugin("show_normals", || Box::new(NormalShader::default()));
            plugins.register_plugin("show_uvs", || Box::new(UVShader::default()));
            plugins.register_plugin("show_instance_id", || Box::new(IDShader::default()));
            plugins.register_plugin("show_primitive_id", || Box::new(PrimIDShader::default()));

            // debugging GI visualizers (support hyphen and underscore names)
            plugins.register_plugin("view_caustics", || Box::new(ViewCausticsShader::default()));
            plugins.register_plugin("view-caustics", || Box::new(ViewCausticsShader::default()));
            plugins.register_plugin("view_global", || Box::new(ViewGlobalPhotonsShader::default()));
            plugins.register_plugin("view-global", || Box::new(ViewGlobalPhotonsShader::default()));
            plugins.register_plugin("view-global-photons", || Box::new(ViewGlobalPhotonsShader::default()));
            plugins.register_plugin("view_irradiance", || Box::new(ViewIrradianceShader::default()));
            plugins.register_plugin("view-irradiance", || Box::new(ViewIrradianceShader::default()));
            Mutex::new(plugins)
        })
    }

    pub fn modifier_plugins() -> &'static Mutex<Plugins<dyn Modifier>> {
        static REG: OnceLock<Mutex<Plugins<dyn Modifier>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn Modifier> = Plugins::new();
            plugins.register_plugin("bump_map", || Box::new(BumpModifier::default()));
            plugins.register_plugin("bumpmap", || Box::new(BumpModifier::default()));
            plugins.register_plugin("bump", || Box::new(BumpModifier::default()));
            plugins.register_plugin("normal_map", || Box::new(NormalMapModifier::default()));
            plugins.register_plugin("normalmap", || Box::new(NormalMapModifier::default()));
            Mutex::new(plugins)
        })
    }

    pub fn light_source_plugins() -> &'static Mutex<Plugins<dyn LightSource>> {
        static REG: OnceLock<Mutex<Plugins<dyn LightSource>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn LightSource> = Plugins::new();
            plugins.register_plugin("point", || Box::new(PointLight::default()));
            plugins.register_plugin("ibl", || Box::new(IBLLight::default()));
            plugins.register_plugin("sphere", || Box::new(SphereLight::default()));
            plugins.register_plugin("directional", || Box::new(DirectionalSpotlight::default()));
            plugins.register_plugin("triangle_mesh", || Box::new(TriangleMeshLight::default()));
            plugins.register_plugin("sunsky", || Box::new(SunSkyLight::default()));
            plugins.register_plugin("cornellbox", || Box::new(CornellBox::default()));
            Mutex::new(plugins)
        })
    }

    pub fn camera_lens_plugins() -> &'static Mutex<Plugins<dyn CameraLens>> {
        static REG: OnceLock<Mutex<Plugins<dyn CameraLens>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn CameraLens> = Plugins::new();
            plugins.register_plugin("pinhole", || Box::new(PinholeLens::default()));
            plugins.register_plugin("thinlens", || Box::new(ThinLens::default()));
            plugins.register_plugin("thin_lens", || Box::new(ThinLens::default())); // alias mirroring Java naming
            plugins.register_plugin("thin-lens", || Box::new(ThinLens::default()));
            Mutex::new(plugins)
        })
    }

    pub fn accel_plugins() -> &'static Mutex<Plugins<dyn AccelerationStructure>> {
        static REG: OnceLock<Mutex<Plugins<dyn AccelerationStructure>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn AccelerationStructure> = Plugins::new();
            // Built-ins available now.
            plugins.register_plugin("null", || Box::new(NullAccelerator::default()));
            plugins.register_plugin("uniformgrid", || Box::new(UniformGrid::default()));
            plugins.register_plugin("uniform_grid", || Box::new(UniformGrid::default()));
            plugins.register_plugin("grid", || Box::new(UniformGrid::default()));
            plugins.register_plugin("bih", || Box::new(BoundingIntervalHierarchy::default()));
            plugins.register_plugin("kdtree", || Box::new(KDTree::default()));
            plugins.register_plugin("kd-tree", || Box::new(KDTree::default()));
            plugins.register_plugin("kd", || Box::new(KDTree::default()));
            Mutex::new(plugins)
        })
    }

    pub fn filter_plugins() -> &'static Mutex<Plugins<dyn Filter>> {
        static REG: OnceLock<Mutex<Plugins<dyn Filter>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn Filter> = Plugins::new();
            plugins.register_plugin("box", || Box::new(BoxFilter::default()));
            plugins.register_plugin("triangle", || Box::new(TriangleFilter::default()));
            plugins.register_plugin("gaussian", || Box::new(GaussianFilter::default()));
            plugins.register_plugin("mitchell", || Box::new(MitchellFilter::default()));
            plugins.register_plugin("lanczos", || Box::new(LanczosFilter::default()));
            plugins.register_plugin("sinc", || Box::new(SincFilter::default()));
            plugins.register_plugin("catmull-rom", || Box::new(CatmullRomFilter::default()));
            plugins.register_plugin("catmull_rom", || Box::new(CatmullRomFilter::default()));
            plugins.register_plugin("catmullrom", || Box::new(CatmullRomFilter::default()));
            plugins.register_plugin("blackman-harris", || Box::new(BlackmanHarrisFilter::default()));
            plugins.register_plugin("blackman_harris", || Box::new(BlackmanHarrisFilter::default()));
            plugins.register_plugin("blackmanharris", || Box::new(BlackmanHarrisFilter::default()));
            plugins.register_plugin("bspline", || Box::new(CubicBSplineFilter::default()));
            plugins.register_plugin("b-spline", || Box::new(CubicBSplineFilter::default()));
            Mutex::new(plugins)
        })
    }

    pub fn bucket_order_plugins() -> &'static Mutex<Plugins<dyn BucketOrder>> {
        static REG: OnceLock<Mutex<Plugins<dyn BucketOrder>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn BucketOrder> = Plugins::new();
            plugins.register_plugin("row", || Box::new(RowBucketOrder));
            plugins.register_plugin("column", || Box::new(ColumnBucketOrder));
            plugins.register_plugin("diagonal", || Box::new(DiagonalBucketOrder));
            plugins.register_plugin("random", || Box::new(RandomBucketOrder));
            plugins.register_plugin("spiral", || Box::new(SpiralBucketOrder));
            plugins.register_plugin("hilbert", || Box::new(HilbertBucketOrder));
            Mutex::new(plugins)
        })
    }

    pub fn gi_engine_plugins() -> &'static Mutex<Plugins<dyn GIEngine>> {
        static REG: OnceLock<Mutex<Plugins<dyn GIEngine>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn GIEngine> = Plugins::new();
            plugins.register_plugin("ambocc", || Box::new(AmbientOcclusionGIEngine::default()));
            plugins.register_plugin("fake", || Box::new(FakeGIEngine::default()));
            plugins.register_plugin("igi", || Box::new(InstantGI::default()));
            plugins.register_plugin("irr-cache", || Box::new(IrradianceCacheGIEngine::default()));
            plugins.register_plugin("path", || Box::new(PathTracingGIEngine::default()));
            Mutex::new(plugins)
        })
    }

    pub fn global_photon_map_plugins() -> &'static Mutex<Plugins<dyn GlobalPhotonMapInterface>> {
        static REG: OnceLock<Mutex<Plugins<dyn GlobalPhotonMapInterface>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn GlobalPhotonMapInterface> = Plugins::new();
            plugins.register_plugin("grid", || Box::new(GridPhotonMap::default()));
            plugins.register_plugin("kd", || Box::new(GlobalPhotonMap::default()));
            Mutex::new(plugins)
        })
    }

    pub fn caustic_photon_map_plugins() -> &'static Mutex<Plugins<dyn CausticPhotonMapInterface>> {
        static REG: OnceLock<Mutex<Plugins<dyn CausticPhotonMapInterface>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn CausticPhotonMapInterface> = Plugins::new();
            plugins.register_plugin("kd", || Box::new(CausticPhotonMap::default()));
            Mutex::new(plugins)
        })
    }

    /// Create a bucket order by name, honoring inverse/reverse prefixes like the Java factory.
    pub fn create_bucket_order(order: &str) -> Option<Box<dyn BucketOrder>> {
        let plugins = Self::bucket_order_plugins().lock().unwrap();
        create_bucket_order(order, |name| plugins.create_object(name))
    }

    pub fn image_sampler_plugins() -> &'static Mutex<Plugins<dyn ImageSampler>> {
        static REG: OnceLock<Mutex<Plugins<dyn ImageSampler>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn ImageSampler> = Plugins::new();
            plugins.register_plugin("null", || Box::new(NullSampler));
            plugins.register_plugin("none", || Box::new(NullSampler));
            plugins.register_plugin("bucket", || Box::new(BucketRenderer::default()));
            plugins.register_plugin("fast", || Box::new(SimpleRenderer::default()));
            plugins.register_plugin("ipr", || Box::new(ProgressiveRenderer::default()));
            plugins.register_plugin("multipass", || Box::new(MultipassRenderer::default()));
            Mutex::new(plugins)
        })
    }

    pub fn bitmap_reader_plugins() -> &'static Mutex<Plugins<dyn BitmapReader>> {
        static REG: OnceLock<Mutex<Plugins<dyn BitmapReader>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn BitmapReader> = Plugins::new();
            plugins.register_plugin("png", || Box::new(PngBitmapIO));
            plugins.register_plugin("tga", || Box::new(TgaBitmapIO));
            plugins.register_plugin("jpg", || Box::new(JpegBitmapIO));
            plugins.register_plugin("jpeg", || Box::new(JpegBitmapIO));
            plugins.register_plugin("hdr", || Box::new(HdrBitmapIO));
            plugins.register_plugin("exr", || Box::new(HdrBitmapIO)); // basic HDR reader fallback
            Mutex::new(plugins)
        })
    }

    pub fn bitmap_writer_plugins() -> &'static Mutex<Plugins<dyn BitmapWriter>> {
        static REG: OnceLock<Mutex<Plugins<dyn BitmapWriter>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn BitmapWriter> = Plugins::new();
            plugins.register_plugin("png", || Box::new(PngBitmapIO));
            plugins.register_plugin("tga", || Box::new(TgaBitmapIO));
            plugins.register_plugin("hdr", || Box::new(HdrBitmapIO));
            plugins.register_plugin("exr", || Box::new(HdrBitmapIO));
            Mutex::new(plugins)
        })
    }

    pub fn parser_plugins() -> &'static Mutex<Plugins<dyn SceneParser>> {
        static REG: OnceLock<Mutex<Plugins<dyn SceneParser>>> = OnceLock::new();
        REG.get_or_init(|| {
            let mut plugins: Plugins<dyn SceneParser> = Plugins::new();
            plugins.register_plugin("itr", || Box::new(ItrParser::default()));
            plugins.register_plugin("ra2", || Box::new(Ra2Parser::default()));
            plugins.register_plugin("ra3", || Box::new(Ra3Parser::default()));
            plugins.register_plugin("rib", || Box::new(ShaveRibParser::default()));
            plugins.register_plugin("tri", || Box::new(TriParser::default()));
            Mutex::new(plugins)
        })
    }

    /// Helper to log unrecognized plugin requests using a consistent message.
    pub fn warn_unknown(category: &str, name: &str) {
        UI::print_warning(Module::ACCEL, format!("Unrecognized {} plugin \"{}\"", category, name));
    }

    /// Default plugin identifiers mirroring Java defaults.
    pub const fn default_accel() -> &'static str { "bih" }
    pub const fn default_filter() -> &'static str { "box" }
    pub const fn default_image_sampler() -> &'static str { "null" }
}
