use crate::core::{RenderObject, Shader, ShadingState};
use crate::core::parameter_list::ParameterList;
use crate::image::Color;
use crate::math::{Matrix4, Point3};
use crate::ITraceAPI;

/// Simple wireframe shader that highlights triangle edges in camera space.
pub struct WireframeShader {
    line_color: Color,
    fill_color: Color,
    width: f32,
    cos_width: f32,
}

impl Default for WireframeShader {
    fn default() -> Self {
        let width = std::f32::consts::PI * 0.5 / 4096.0;
        Self {
            line_color: Color::BLACK,
            fill_color: Color::WHITE,
            width,
            cos_width: width.cos(),
        }
    }
}

impl RenderObject for WireframeShader {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.line_color = pl.get_color("line", self.line_color);
        self.fill_color = pl.get_color("fill", self.fill_color);
        self.width = pl.get_float("width", self.width);
        self.cos_width = self.width.cos();
        true
    }
}

impl WireframeShader {
    fn get_fill_color(&self) -> Color {
        self.fill_color
    }

    fn get_line_color(&self) -> Color {
        self.line_color
    }
}

impl Shader for WireframeShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        let mut tri = [Point3::default(); 3];
        if !state.get_triangle_points(&mut tri) {
            return self.get_fill_color();
        }
        let Some(mut center) = state.point().copied() else { return self.get_fill_color(); };
        let w2c: Matrix4 = state.world_to_camera();
        center = w2c.transform_p(&center);
        for p in &mut tri {
            *p = w2c.transform_p(&state.transform_object_to_world(p));
        }

        let center_len_sq = center.x * center.x + center.y * center.y + center.z * center.z;
        if center_len_sq <= 0.0 {
            return self.get_fill_color();
        }
        let cn = 1.0 / center_len_sq.sqrt();

        for i in 0..3 {
            let i2 = if i == 0 { 2 } else { i - 1 };
            let p0 = tri[i];
            let p1 = tri[i2];
            let edge_x = p1.x - p0.x;
            let edge_y = p1.y - p0.y;
            let edge_z = p1.z - p0.z;
            let dist_sq = p0.distance_to_squared(&p1);
            if dist_sq <= 0.0 {
                continue;
            }
            let t = ((center.x - p0.x) * edge_x + (center.y - p0.y) * edge_y + (center.z - p0.z) * edge_z) / dist_sq;
            let projx = (1.0 - t) * p0.x + t * p1.x;
            let projy = (1.0 - t) * p0.y + t * p1.y;
            let projz = (1.0 - t) * p0.z + t * p1.z;
            let proj_len_sq = projx * projx + projy * projy + projz * projz;
            if proj_len_sq <= 0.0 {
                continue;
            }
            let n = 1.0 / proj_len_sq.sqrt();
            let dot = projx * center.x + projy * center.y + projz * center.z;
            if dot * n * cn >= self.cos_width {
                return self.get_line_color();
            }
        }
        self.get_fill_color()
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
