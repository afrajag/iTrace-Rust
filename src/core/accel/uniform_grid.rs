use std::sync::Arc;

use crate::core::{AccelerationStructure, IntersectionState, PrimitiveList};
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Vector3};
use crate::system::{Module, Timer, UI};
use crate::util::IntArray;
use crate::math::MathUtils;

/// Uniform grid accelerator mirroring the Java implementation.
pub struct UniformGrid {
    nx: i32,
    ny: i32,
    nz: i32,
    primitives: Option<Arc<dyn PrimitiveList>>,
    bounds: Option<BoundingBox>,
    cells: Vec<Option<Vec<i32>>>,
    voxelwx: f32,
    voxelwy: f32,
    voxelwz: f32,
    inv_voxelwx: f32,
    inv_voxelwy: f32,
    inv_voxelwz: f32,
}

impl Default for UniformGrid {
    fn default() -> Self {
        Self {
            nx: 0,
            ny: 0,
            nz: 0,
            primitives: None,
            bounds: None,
            cells: Vec::new(),
            voxelwx: 0.0,
            voxelwy: 0.0,
            voxelwz: 0.0,
            inv_voxelwx: 0.0,
            inv_voxelwy: 0.0,
            inv_voxelwz: 0.0,
        }
    }
}

impl UniformGrid {
    fn grid_index(&self, x: f32, y: f32, z: f32, i: &mut [i32; 3], bounds: &BoundingBox) {
        i[0] = MathUtils::clamp_i(((x - bounds.minimum().x) * self.inv_voxelwx) as i32, 0, self.nx - 1);
        i[1] = MathUtils::clamp_i(((y - bounds.minimum().y) * self.inv_voxelwy) as i32, 0, self.ny - 1);
        i[2] = MathUtils::clamp_i(((z - bounds.minimum().z) * self.inv_voxelwz) as i32, 0, self.nz - 1);
    }
}

impl AccelerationStructure for UniformGrid {
    fn build(&mut self, primitives: Arc<dyn PrimitiveList>) {
        let mut timer = Timer::new();
        timer.start();
        self.primitives = Some(primitives.clone());
        let n = primitives.get_num_primitives();
        let Some(mut bounds) = primitives.get_world_bounds(None) else {
            self.bounds = None;
            self.cells.clear();
            return;
        };
        bounds.enlarge_ulps();
        let w: Vector3 = bounds.extents();
        let s = ((w.x * w.y * w.z) / n.max(1) as f32).cbrt() as f64;
        self.nx = MathUtils::clamp_i(((w.x as f64 / s) + 0.5) as i32, 1, 128);
        self.ny = MathUtils::clamp_i(((w.y as f64 / s) + 0.5) as i32, 1, 128);
        self.nz = MathUtils::clamp_i(((w.z as f64 / s) + 0.5) as i32, 1, 128);
        self.voxelwx = w.x / self.nx as f32;
        self.voxelwy = w.y / self.ny as f32;
        self.voxelwz = w.z / self.nz as f32;
        self.inv_voxelwx = 1.0 / self.voxelwx;
        self.inv_voxelwy = 1.0 / self.voxelwy;
        self.inv_voxelwz = 1.0 / self.voxelwz;
        UI::print_detailed(Module::ACCEL, format!("Creating grid: {}x{}x{} ...", self.nx, self.ny, self.nz));

        let cell_count = (self.nx * self.ny * self.nz) as usize;
        let mut build_cells: Vec<Option<IntArray>> = vec![None; cell_count];
        let mut imin = [0i32; 3];
        let mut imax = [0i32; 3];
        let mut num_cells_per_object = 0i64;

        for i in 0..n {
            self.grid_index(
                primitives.get_primitive_bound(i, 0),
                primitives.get_primitive_bound(i, 2),
                primitives.get_primitive_bound(i, 4),
                &mut imin,
                &bounds,
            );
            self.grid_index(
                primitives.get_primitive_bound(i, 1),
                primitives.get_primitive_bound(i, 3),
                primitives.get_primitive_bound(i, 5),
                &mut imax,
                &bounds,
            );
            for ix in imin[0]..=imax[0] {
                for iy in imin[1]..=imax[1] {
                    for iz in imin[2]..=imax[2] {
                        let idx = (ix + self.nx * iy + self.nx * self.ny * iz) as usize;
                        let cell = build_cells[idx].get_or_insert_with(IntArray::new);
                        cell.add(i);
                        num_cells_per_object += 1;
                    }
                }
            }
        }

        UI::print_detailed(Module::ACCEL, "Building cells ...");
        let mut num_empty = 0usize;
        let mut num_in_full = 0usize;
        self.cells = vec![None; cell_count];
        for (i, cell) in build_cells.into_iter().enumerate() {
            if let Some(c) = cell {
                if c.get_size() == 0 {
                    num_empty += 1;
                } else {
                    num_in_full += c.get_size();
                    self.cells[i] = Some(c.trim());
                }
            } else {
                num_empty += 1;
            }
        }

        timer.end();
        UI::print_detailed(Module::ACCEL, "Uniform grid statistics:");
        UI::print_detailed(Module::ACCEL, format!("  * Grid cells:          {}", self.cells.len()));
        UI::print_detailed(Module::ACCEL, format!("  * Used cells:          {}", self.cells.len() - num_empty));
        UI::print_detailed(Module::ACCEL, format!("  * Empty cells:         {}", num_empty));
        UI::print_detailed(Module::ACCEL, format!("  * Occupancy:           {:.2}%", 100.0 * (self.cells.len() - num_empty) as f32 / self.cells.len() as f32));
        UI::print_detailed(Module::ACCEL, format!("  * Objects/Cell:        {:.2}", num_in_full as f32 / self.cells.len() as f32));
        let used_cells = (self.cells.len() - num_empty).max(1);
        UI::print_detailed(Module::ACCEL, format!("  * Objects/Used Cell:   {:.2}", num_in_full as f32 / used_cells as f32));
        UI::print_detailed(Module::ACCEL, format!("  * Cells/Object:        {:.2}", num_cells_per_object as f32 / n as f32));
        UI::print_detailed(Module::ACCEL, format!("  * Build time:          {}", timer));
        self.bounds = Some(bounds);
    }

    fn intersect(&self, r: &mut Ray, state: &mut IntersectionState) {
        let (Some(bounds), Some(primitives)) = (self.bounds.as_ref(), self.primitives.as_ref()) else {
            return;
        };
        let mut interval_min = r.get_min();
        let mut interval_max = r.get_max();

        let org_x = r.ox;
        let dir_x = r.dx;
        let inv_dir_x = 1.0 / dir_x;
        let mut t1 = (bounds.minimum().x - org_x) * inv_dir_x;
        let mut t2 = (bounds.maximum().x - org_x) * inv_dir_x;
        if inv_dir_x > 0.0 {
            if t1 > interval_min {
                interval_min = t1;
            }
            if t2 < interval_max {
                interval_max = t2;
            }
        } else {
            if t2 > interval_min {
                interval_min = t2;
            }
            if t1 < interval_max {
                interval_max = t1;
            }
        }
        if interval_min > interval_max {
            return;
        }

        let org_y = r.oy;
        let dir_y = r.dy;
        let inv_dir_y = 1.0 / dir_y;
        t1 = (bounds.minimum().y - org_y) * inv_dir_y;
        t2 = (bounds.maximum().y - org_y) * inv_dir_y;
        if inv_dir_y > 0.0 {
            if t1 > interval_min {
                interval_min = t1;
            }
            if t2 < interval_max {
                interval_max = t2;
            }
        } else {
            if t2 > interval_min {
                interval_min = t2;
            }
            if t1 < interval_max {
                interval_max = t1;
            }
        }
        if interval_min > interval_max {
            return;
        }

        let org_z = r.oz;
        let dir_z = r.dz;
        let inv_dir_z = 1.0 / dir_z;
        t1 = (bounds.minimum().z - org_z) * inv_dir_z;
        t2 = (bounds.maximum().z - org_z) * inv_dir_z;
        if inv_dir_z > 0.0 {
            if t1 > interval_min {
                interval_min = t1;
            }
            if t2 < interval_max {
                interval_max = t2;
            }
        } else {
            if t2 > interval_min {
                interval_min = t2;
            }
            if t1 < interval_max {
                interval_max = t1;
            }
        }
        if interval_min > interval_max {
            return;
        }

        // box is hit at [interval_min, interval_max]
        let org_x = org_x + interval_min * dir_x;
        let org_y = org_y + interval_min * dir_y;
        let org_z = org_z + interval_min * dir_z;

        // locate starting cell and set up DDA
        let mut indx_x = ((org_x - bounds.minimum().x) * self.inv_voxelwx) as i32;
        if indx_x < 0 {
            indx_x = 0;
        } else if indx_x >= self.nx {
            indx_x = self.nx - 1;
        }
        let (step_x, stop_x, delta_x, mut tnext_x) = if dir_x.abs() < 1e-6 {
            (0, indx_x, 0.0, f32::INFINITY)
        } else if dir_x > 0.0 {
            let delta = self.voxelwx * inv_dir_x;
            let tnext = interval_min + (((indx_x + 1) as f32 * self.voxelwx + bounds.minimum().x - org_x) * inv_dir_x);
            (1, self.nx, delta, tnext)
        } else {
            let delta = -self.voxelwx * inv_dir_x;
            let tnext = interval_min + ((indx_x as f32 * self.voxelwx + bounds.minimum().x - org_x) * inv_dir_x);
            (-1, -1, delta, tnext)
        };

        let mut indx_y = ((org_y - bounds.minimum().y) * self.inv_voxelwy) as i32;
        if indx_y < 0 {
            indx_y = 0;
        } else if indx_y >= self.ny {
            indx_y = self.ny - 1;
        }
        let (step_y, stop_y, delta_y, mut tnext_y) = if dir_y.abs() < 1e-6 {
            (0, indx_y, 0.0, f32::INFINITY)
        } else if dir_y > 0.0 {
            let delta = self.voxelwy * inv_dir_y;
            let tnext = interval_min + (((indx_y + 1) as f32 * self.voxelwy + bounds.minimum().y - org_y) * inv_dir_y);
            (1, self.ny, delta, tnext)
        } else {
            let delta = -self.voxelwy * inv_dir_y;
            let tnext = interval_min + ((indx_y as f32 * self.voxelwy + bounds.minimum().y - org_y) * inv_dir_y);
            (-1, -1, delta, tnext)
        };

        let mut indx_z = ((org_z - bounds.minimum().z) * self.inv_voxelwz) as i32;
        if indx_z < 0 {
            indx_z = 0;
        } else if indx_z >= self.nz {
            indx_z = self.nz - 1;
        }
        let (step_z, stop_z, delta_z, mut tnext_z) = if dir_z.abs() < 1e-6 {
            (0, indx_z, 0.0, f32::INFINITY)
        } else if dir_z > 0.0 {
            let delta = self.voxelwz * inv_dir_z;
            let tnext = interval_min + (((indx_z + 1) as f32 * self.voxelwz + bounds.minimum().z - org_z) * inv_dir_z);
            (1, self.nz, delta, tnext)
        } else {
            let delta = -self.voxelwz * inv_dir_z;
            let tnext = interval_min + ((indx_z as f32 * self.voxelwz + bounds.minimum().z - org_z) * inv_dir_z);
            (-1, -1, delta, tnext)
        };

        let cellstep_x = step_x;
        let cellstep_y = step_y * self.nx;
        let cellstep_z = step_z * self.nx * self.ny;
        let mut cell = (indx_x + indx_y * self.nx + indx_z * self.nx * self.ny) as usize;

        loop {
            if tnext_x < tnext_y && tnext_x < tnext_z {
                if let Some(list) = &self.cells[cell] {
                    for &i in list.iter() {
                        primitives.intersect_primitive(r, i, state);
                    }
                    if state.hit() && r.get_max() < tnext_x && r.get_max() < interval_max {
                        return;
                    }
                }
                interval_min = tnext_x;
                if interval_min > interval_max {
                    return;
                }
                indx_x += step_x;
                if indx_x == stop_x {
                    return;
                }
                tnext_x += delta_x;
                cell = (cell as i32 + cellstep_x) as usize;
            } else if tnext_y < tnext_z {
                if let Some(list) = &self.cells[cell] {
                    for &i in list.iter() {
                        primitives.intersect_primitive(r, i, state);
                    }
                    if state.hit() && r.get_max() < tnext_y && r.get_max() < interval_max {
                        return;
                    }
                }
                interval_min = tnext_y;
                if interval_min > interval_max {
                    return;
                }
                indx_y += step_y;
                if indx_y == stop_y {
                    return;
                }
                tnext_y += delta_y;
                cell = (cell as i32 + cellstep_y) as usize;
            } else {
                if let Some(list) = &self.cells[cell] {
                    for &i in list.iter() {
                        primitives.intersect_primitive(r, i, state);
                    }
                    if state.hit() && r.get_max() < tnext_z && r.get_max() < interval_max {
                        return;
                    }
                }
                interval_min = tnext_z;
                if interval_min > interval_max {
                    return;
                }
                indx_z += step_z;
                if indx_z == stop_z {
                    return;
                }
                tnext_z += delta_z;
                cell = (cell as i32 + cellstep_z) as usize;
            }
        }
    }
}
