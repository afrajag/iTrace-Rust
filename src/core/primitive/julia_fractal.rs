use crate::core::{IntersectionState, PrimitiveList, RenderObject, ShadingState};
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Solvers, Vector3};
use crate::ITraceAPI;

/// Quaternion Julia fractal primitive.
pub struct JuliaFractal {
    cx: f32,
    cy: f32,
    cz: f32,
    cw: f32,
    max_iterations: i32,
    epsilon: f32,
}

const BOUNDING_RADIUS: f32 = 1.7320508;
const BOUNDING_RADIUS2: f32 = 3.0;
const ESCAPE_THRESHOLD: f32 = 1e1;
const DELTA: f32 = 1e-4;

impl Default for JuliaFractal {
    fn default() -> Self {
        Self {
            cw: -0.4,
            cx: 0.2,
            cy: 0.3,
            cz: -0.2,
            max_iterations: 15,
            epsilon: 0.00001,
        }
    }
}

impl RenderObject for JuliaFractal {
    fn update(&mut self, pl: &mut crate::core::parameter_list::ParameterList, _api: &mut ITraceAPI) -> bool {
        self.max_iterations = pl.get_int("iterations", self.max_iterations);
        self.epsilon = pl.get_float("epsilon", self.epsilon);
        self.cw = pl.get_float("cw", self.cw);
        self.cx = pl.get_float("cx", self.cx);
        self.cy = pl.get_float("cy", self.cy);
        self.cz = pl.get_float("cz", self.cz);
        true
    }
}

impl PrimitiveList for JuliaFractal {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let mut bounds = BoundingBox::from_size(BOUNDING_RADIUS);
        if let Some(m) = o2w { bounds = m.transform_bbox(&bounds); }
        Some(bounds)
    }

    fn get_num_primitives(&self) -> i32 { 1 }

    fn get_primitive_bound(&self, _prim_id: i32, i: i32) -> f32 {
        if (i & 1) == 0 { -BOUNDING_RADIUS } else { BOUNDING_RADIUS }
    }

    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut IntersectionState) {
        let qc = ray.ox * ray.ox + ray.oy * ray.oy + ray.oz * ray.oz - BOUNDING_RADIUS2;
        let mut qt = ray.min();
        if qc > 0.0 {
            let qa = ray.dx * ray.dx + ray.dy * ray.dy + ray.dz * ray.dz;
            let qb = 2.0 * (ray.dx * ray.ox + ray.dy * ray.oy + ray.dz * ray.oz);
            if let Some(t) = Solvers::solve_quadric(qa as f64, qb as f64, qc as f64) {
                if t[0] >= ray.max() as f64 || t[1] <= ray.min() as f64 {
                    return;
                }
                qt = t[0] as f32;
            } else {
                return;
            }
        }
        let mut rox = ray.ox + qt * ray.dx;
        let mut roy = ray.oy + qt * ray.dy;
        let mut roz = ray.oz + qt * ray.dz;
        let inv_ray_len = 1.0 / (ray.dx * ray.dx + ray.dy * ray.dy + ray.dz * ray.dz).sqrt();
        loop {
            let mut zw = rox;
            let mut zx = roy;
            let mut zy = roz;
            let mut zz = 0.0;
            let mut zpw = 1.0;
            let mut zpx = 0.0;
            let mut zpy = 0.0;
            let mut zpz = 0.0;
            let mut dotz = 0.0;
            for _ in 0..self.max_iterations {
                let nw = zw * zpw - zx * zpx - zy * zpy - zz * zpz;
                let nx = zw * zpx + zx * zpw + zy * zpz - zz * zpy;
                let ny = zw * zpy + zy * zpw + zz * zpx - zx * zpz;
                zpz = 2.0 * (zw * zpz + zz * zpw + zx * zpy - zy * zpx);
                zpw = 2.0 * nw;
                zpx = 2.0 * nx;
                zpy = 2.0 * ny;

                let nwz = zw * zw - zx * zx - zy * zy - zz * zz + self.cw;
                zx = 2.0 * zw * zx + self.cx;
                zy = 2.0 * zw * zy + self.cy;
                zz = 2.0 * zw * zz + self.cz;
                zw = nwz;
                dotz = zw * zw + zx * zx + zy * zy + zz * zz;
                if dotz > ESCAPE_THRESHOLD { break; }
            }
            let norm_z = dotz.sqrt();
            let dist = 0.5 * norm_z * norm_z.ln() / length(zpw, zpx, zpy, zpz);
            rox += dist * ray.dx;
            roy += dist * ray.dy;
            roz += dist * ray.dz;
            qt += dist;
            if dist * inv_ray_len < self.epsilon {
                break;
            }
            if rox * rox + roy * roy + roz * roz > BOUNDING_RADIUS2 {
                return;
            }
        }
        if !ray.is_inside(qt) {
            return;
        }
        ray.set_max(qt);
        state.set_intersection(0);
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        if let Some(ray) = state.ray().cloned() {
            let mut p = Point3::default();
            ray.point_into(&mut p);
            state.set_point(p);
        }
            let parent_ptr = state.instance_ptr();
            if parent_ptr.is_null() {
                return;
            }
            // Safety: pointer originates from the scene's owned instance list.
            let parent = unsafe { &*parent_ptr };
        let p = state.transform_world_to_object(state.point().unwrap());

        let mut gx1w = p.x - DELTA;
        let mut gx1x = p.y;
        let mut gx1y = p.z;
        let mut gx1z = 0.0;
        let mut gx2w = p.x + DELTA;
        let mut gx2x = p.y;
        let mut gx2y = p.z;
        let mut gx2z = 0.0;

        let mut gy1w = p.x;
        let mut gy1x = p.y - DELTA;
        let mut gy1y = p.z;
        let mut gy1z = 0.0;
        let mut gy2w = p.x;
        let mut gy2x = p.y + DELTA;
        let mut gy2y = p.z;
        let mut gy2z = 0.0;

        let mut gz1w = p.x;
        let mut gz1x = p.y;
        let mut gz1y = p.z - DELTA;
        let mut gz1z = 0.0;
        let mut gz2w = p.x;
        let mut gz2x = p.y;
        let mut gz2y = p.z + DELTA;
        let mut gz2z = 0.0;

        for _ in 0..self.max_iterations {
            let nw = gx1w * gx1w - gx1x * gx1x - gx1y * gx1y - gx1z * gx1z + self.cw;
            gx1x = 2.0 * gx1w * gx1x + self.cx;
            gx1y = 2.0 * gx1w * gx1y + self.cy;
            gx1z = 2.0 * gx1w * gx1z + self.cz;
            gx1w = nw;

            let nw = gx2w * gx2w - gx2x * gx2x - gx2y * gx2y - gx2z * gx2z + self.cw;
            gx2x = 2.0 * gx2w * gx2x + self.cx;
            gx2y = 2.0 * gx2w * gx2y + self.cy;
            gx2z = 2.0 * gx2w * gx2z + self.cz;
            gx2w = nw;

            let nw = gy1w * gy1w - gy1x * gy1x - gy1y * gy1y - gy1z * gy1z + self.cw;
            gy1x = 2.0 * gy1w * gy1x + self.cx;
            gy1y = 2.0 * gy1w * gy1y + self.cy;
            gy1z = 2.0 * gy1w * gy1z + self.cz;
            gy1w = nw;

            let nw = gy2w * gy2w - gy2x * gy2x - gy2y * gy2y - gy2z * gy2z + self.cw;
            gy2x = 2.0 * gy2w * gy2x + self.cx;
            gy2y = 2.0 * gy2w * gy2y + self.cy;
            gy2z = 2.0 * gy2w * gy2z + self.cz;
            gy2w = nw;

            let nw = gz1w * gz1w - gz1x * gz1x - gz1y * gz1y - gz1z * gz1z + self.cw;
            gz1x = 2.0 * gz1w * gz1x + self.cx;
            gz1y = 2.0 * gz1w * gz1y + self.cy;
            gz1z = 2.0 * gz1w * gz1z + self.cz;
            gz1w = nw;

            let nw = gz2w * gz2w - gz2x * gz2x - gz2y * gz2y - gz2z * gz2z + self.cw;
            gz2x = 2.0 * gz2w * gz2x + self.cx;
            gz2y = 2.0 * gz2w * gz2y + self.cy;
            gz2z = 2.0 * gz2w * gz2z + self.cz;
            gz2w = nw;
        }

        let grad_x = length(gx2w, gx2x, gx2y, gx2z) - length(gx1w, gx1x, gx1y, gx1z);
        let grad_y = length(gy2w, gy2x, gy2y, gy2z) - length(gy1w, gy1x, gy1y, gy1z);
        let grad_z = length(gz2w, gz2x, gz2y, gz2z) - length(gz1w, gz1x, gz1y, gz1z);
        let mut n = Vector3::new(grad_x, grad_y, grad_z);
        n = state.transform_normal_object_to_world(&n);
        n.normalize();
        state.set_normal(n);
        state.set_geo_normal(n);
        state.set_basis(OrthoNormalBasis::make_from_w(state.normal().unwrap()));

        if let Some(mut pt) = state.point().cloned() {
            pt.x += state.normal().unwrap().x * self.epsilon * 20.0;
            pt.y += state.normal().unwrap().y * self.epsilon * 20.0;
            pt.z += state.normal().unwrap().z * self.epsilon * 20.0;
            state.set_point(pt);
        }

        state.set_shader(parent.get_shader(0));
        state.set_modifier(parent.get_modifier(0));
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}

fn length(w: f32, x: f32, y: f32, z: f32) -> f32 {
    (w * w + x * x + y * y + z * z).sqrt()
}
