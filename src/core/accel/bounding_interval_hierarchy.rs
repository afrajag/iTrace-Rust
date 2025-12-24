use std::sync::Arc;

use crate::core::{AccelerationStructure, IntersectionState, PrimitiveList};
use crate::core::ray::Ray;
use crate::math::BoundingBox;
use crate::system::{Memory, Timer, UI, Module};
use crate::util::IntArray;

/// Bounding Interval Hierarchy accelerator (BIH) translated from the Java implementation.
pub struct BoundingIntervalHierarchy {
    tree: Vec<i32>,
    objects: Vec<i32>,
    primitives: Option<Arc<dyn PrimitiveList>>,
    bounds: Option<BoundingBox>,
    max_prims: i32,
}

impl Default for BoundingIntervalHierarchy {
    fn default() -> Self {
        Self {
            tree: Vec::new(),
            objects: Vec::new(),
            primitives: None,
            bounds: None,
            max_prims: 2,
        }
    }
}

struct BuildStats {
    num_nodes: i32,
    num_leaves: i32,
    sum_objects: i32,
    min_objects: i32,
    max_objects: i32,
    sum_depth: i32,
    min_depth: i32,
    max_depth: i32,
    num_leaves0: i32,
    num_leaves1: i32,
    num_leaves2: i32,
    num_leaves3: i32,
    num_leaves4: i32,
    num_leaves4p: i32,
    num_bvh2: i32,
}

impl BuildStats {
    fn new() -> Self {
        Self {
            num_nodes: 0,
            num_leaves: 0,
            sum_objects: 0,
            min_objects: i32::MAX,
            max_objects: i32::MIN,
            sum_depth: 0,
            min_depth: i32::MAX,
            max_depth: i32::MIN,
            num_leaves0: 0,
            num_leaves1: 0,
            num_leaves2: 0,
            num_leaves3: 0,
            num_leaves4: 0,
            num_leaves4p: 0,
            num_bvh2: 0,
        }
    }

    fn update_inner(&mut self) {
        self.num_nodes += 1;
    }

    fn update_bvh2(&mut self) {
        self.num_bvh2 += 1;
    }

    fn update_leaf(&mut self, depth: i32, n: i32) {
        self.num_leaves += 1;
        self.min_depth = self.min_depth.min(depth);
        self.max_depth = self.max_depth.max(depth);
        self.sum_depth += depth;
        self.min_objects = self.min_objects.min(n);
        self.max_objects = self.max_objects.max(n);
        self.sum_objects += n;
        match n {
            0 => self.num_leaves0 += 1,
            1 => self.num_leaves1 += 1,
            2 => self.num_leaves2 += 1,
            3 => self.num_leaves3 += 1,
            4 => self.num_leaves4 += 1,
            _ => self.num_leaves4p += 1,
        }
    }

    fn print_stats(&self) {
        UI::print_detailed(Module::ACCEL, "Tree stats:");
        UI::print_detailed(Module::ACCEL, format!("  * Nodes:          {}", self.num_nodes));
        UI::print_detailed(Module::ACCEL, format!("  * Leaves:         {}", self.num_leaves));
        UI::print_detailed(Module::ACCEL, format!("  * Objects: min    {}", self.min_objects));
        UI::print_detailed(Module::ACCEL, format!("             avg    {:.2}", self.sum_objects as f32 / self.num_leaves as f32));
        let denom = (self.num_leaves - self.num_leaves0).max(1);
        UI::print_detailed(Module::ACCEL, format!("           avg(n>0) {:.2}", self.sum_objects as f32 / denom as f32));
        UI::print_detailed(Module::ACCEL, format!("             max    {}", self.max_objects));
        UI::print_detailed(Module::ACCEL, format!("  * Depth:   min    {}", self.min_depth));
        UI::print_detailed(Module::ACCEL, format!("             avg    {:.2}", self.sum_depth as f32 / self.num_leaves as f32));
        UI::print_detailed(Module::ACCEL, format!("             max    {}", self.max_depth));
        UI::print_detailed(Module::ACCEL, format!("  * Leaves w/: N=0  {:3}%", 100 * self.num_leaves0 / self.num_leaves));
        UI::print_detailed(Module::ACCEL, format!("               N=1  {:3}%", 100 * self.num_leaves1 / self.num_leaves));
        UI::print_detailed(Module::ACCEL, format!("               N=2  {:3}%", 100 * self.num_leaves2 / self.num_leaves));
        UI::print_detailed(Module::ACCEL, format!("               N=3  {:3}%", 100 * self.num_leaves3 / self.num_leaves));
        UI::print_detailed(Module::ACCEL, format!("               N=4  {:3}%", 100 * self.num_leaves4 / self.num_leaves));
        UI::print_detailed(Module::ACCEL, format!("               N>4  {:3}%", 100 * self.num_leaves4p / self.num_leaves));
        let denom_bvh2 = (self.num_nodes + self.num_leaves - 2 * self.num_bvh2).max(1);
        UI::print_detailed(Module::ACCEL, format!("  * BVH2 nodes:     {} ({:3}% )", self.num_bvh2, 100 * self.num_bvh2 / denom_bvh2));
    }
}

impl BoundingIntervalHierarchy {
    fn create_node(temp_tree: &mut IntArray, node_index: usize, left: i32, right: i32) {
        temp_tree.set(node_index + 0, (3 << 30) | left);
        temp_tree.set(node_index + 1, right - left + 1);
    }

    fn build_hierarchy(&mut self, temp_tree: &mut IntArray, stats: &mut BuildStats, bounds: &BoundingBox) {
        temp_tree.add(3 << 30); // dummy leaf
        temp_tree.add(0);
        temp_tree.add(0);
        if self.objects.is_empty() {
            return;
        }
        let mut grid_box = [
            bounds.minimum().x,
            bounds.maximum().x,
            bounds.minimum().y,
            bounds.maximum().y,
            bounds.minimum().z,
            bounds.maximum().z,
        ];
        let mut node_box = grid_box;
        self.subdivide(0, (self.objects.len() as i32) - 1, temp_tree, &mut grid_box, &mut node_box, 0, 1, stats);
    }

    #[allow(clippy::too_many_arguments)]
    fn subdivide(
        &mut self,
        left: i32,
        mut right: i32,
        temp_tree: &mut IntArray,
        grid_box: &mut [f32; 6],
        node_box: &mut [f32; 6],
        mut node_index: usize,
        depth: i32,
        stats: &mut BuildStats,
    ) {
        if (right - left + 1) <= self.max_prims || depth >= 64 {
            stats.update_leaf(depth, right - left + 1);
            Self::create_node(temp_tree, node_index, left, right);
            return;
        }

        let mut axis = -1;
        let mut prev_axis;
        let mut right_orig;
        let mut clip_l: f32;
        let mut clip_r: f32;
        let mut prev_clip = f32::NAN;
        let mut split = f32::NAN;
        let mut prev_split;
        let mut was_left = true;

        loop {
            prev_axis = axis;
            prev_split = split;
            let d = [grid_box[1] - grid_box[0], grid_box[3] - grid_box[2], grid_box[5] - grid_box[4]];
            if d[0] < 0.0 || d[1] < 0.0 || d[2] < 0.0 {
                UI::print_error(Module::ACCEL, "Negative node extents encountered in BIH build".to_string());
                return;
            }
            for i in 0..3 {
                if node_box[2 * i + 1] < grid_box[2 * i] || node_box[2 * i] > grid_box[2 * i + 1] {
                    UI::print_error(Module::ACCEL, format!("Invalid node overlap ({} objects)", right - left + 1));
                    return;
                }
            }

            if d[0] > d[1] && d[0] > d[2] {
                axis = 0;
            } else if d[1] > d[2] {
                axis = 1;
            } else {
                axis = 2;
            }
            split = 0.5 * (grid_box[2 * axis as usize] + grid_box[2 * axis as usize + 1]);

            clip_l = f32::NEG_INFINITY;
            clip_r = f32::INFINITY;
            right_orig = right;
            let mut node_l = f32::INFINITY;
            let mut node_r = f32::NEG_INFINITY;
            let mut i = left;
            while i <= right {
                let obj = self.objects[i as usize];
                let minb = self.primitives.as_ref().unwrap().get_primitive_bound(obj, 2 * axis + 0);
                let maxb = self.primitives.as_ref().unwrap().get_primitive_bound(obj, 2 * axis + 1);
                let center = 0.5 * (minb + maxb);
                if center <= split {
                    i += 1;
                    if clip_l < maxb {
                        clip_l = maxb;
                    }
                } else {
                    self.objects.swap(i as usize, right as usize);
                    right -= 1;
                    if clip_r > minb {
                        clip_r = minb;
                    }
                }
                if node_l > minb {
                    node_l = minb;
                }
                if node_r < maxb {
                    node_r = maxb;
                }
            }

            if node_l > node_box[2 * axis as usize] && node_r < node_box[2 * axis as usize + 1] {
                let node_box_w = node_box[2 * axis as usize + 1] - node_box[2 * axis as usize];
                let node_new_w = node_r - node_l;
                if 1.3 * node_new_w < node_box_w {
                    stats.update_bvh2();
                    let next_index = temp_tree.get_size();
                    temp_tree.add(0);
                    temp_tree.add(0);
                    temp_tree.add(0);
                    stats.update_inner();
                    temp_tree.set(node_index + 0, (axis << 30) | (1 << 29) | (next_index as i32));
                    temp_tree.set(node_index + 1, f32::to_bits(node_l) as i32);
                    temp_tree.set(node_index + 2, f32::to_bits(node_r) as i32);
                    node_box[2 * axis as usize] = node_l;
                    node_box[2 * axis as usize + 1] = node_r;
                    self.subdivide(left, right_orig, temp_tree, grid_box, node_box, next_index, depth + 1, stats);
                    return;
                }
            }

            if right == right_orig {
                if clip_l <= split && grid_box[2 * axis as usize + 1] != split {
                    grid_box[2 * axis as usize + 1] = split;
                    prev_clip = clip_l;
                    was_left = true;
                    continue;
                }
                if prev_axis == axis && prev_split == split {
                    stats.update_leaf(depth, right - left + 1);
                    Self::create_node(temp_tree, node_index, left, right);
                    return;
                }
                grid_box[2 * axis as usize + 1] = split;
                prev_clip = f32::NAN;
            } else if left > right {
                let right_val = right;
                right = right_orig;
                if clip_r >= split && grid_box[2 * axis as usize] != split {
                    grid_box[2 * axis as usize] = split;
                    prev_clip = clip_r;
                    was_left = false;
                    continue;
                }
                if prev_axis == axis && prev_split == split {
                    stats.update_leaf(depth, right_val - left + 1);
                    Self::create_node(temp_tree, node_index, left, right_val);
                    return;
                }
                grid_box[2 * axis as usize] = split;
                prev_clip = f32::NAN;
            } else {
                if prev_axis != -1 && !prev_clip.is_nan() {
                    let next_index = temp_tree.get_size();
                    temp_tree.add(0);
                    temp_tree.add(0);
                    temp_tree.add(0);
                    stats.update_inner();
                    if was_left {
                        temp_tree.set(node_index + 0, (prev_axis << 30) | (next_index as i32));
                        temp_tree.set(node_index + 1, f32::to_bits(prev_clip) as i32);
                        temp_tree.set(node_index + 2, f32::to_bits(f32::INFINITY) as i32);
                    } else {
                        temp_tree.set(node_index + 0, (prev_axis << 30) | (next_index as i32 - 3));
                        temp_tree.set(node_index + 1, f32::to_bits(f32::NEG_INFINITY) as i32);
                        temp_tree.set(node_index + 2, f32::to_bits(prev_clip) as i32);
                    }
                    let depth_inc = depth + 1;
                    stats.update_leaf(depth_inc, 0);
                    node_index = next_index;
                }
                break;
            }
        }

        let next_index = temp_tree.get_size();
        let nl = right - left + 1;
        let nr = right_orig - (right + 1) + 1;
        let mut next_index_val = next_index as i32;
        if nl > 0 {
            temp_tree.add(0);
            temp_tree.add(0);
            temp_tree.add(0);
        } else {
            next_index_val -= 3;
        }
        if nr > 0 {
            temp_tree.add(0);
            temp_tree.add(0);
            temp_tree.add(0);
        }
        stats.update_inner();
        temp_tree.set(node_index + 0, (axis << 30) | next_index_val);
        temp_tree.set(node_index + 1, f32::to_bits(clip_l) as i32);
        temp_tree.set(node_index + 2, f32::to_bits(clip_r) as i32);

        let mut grid_box_l = *grid_box;
        let mut grid_box_r = *grid_box;
        let mut node_box_l = *node_box;
        let mut node_box_r = *node_box;
        grid_box_l[2 * axis as usize + 1] = split;
        grid_box_r[2 * axis as usize] = split;
        node_box_l[2 * axis as usize + 1] = clip_l;
        node_box_r[2 * axis as usize] = clip_r;

        if nl > 0 {
            self.subdivide(left, right, temp_tree, &mut grid_box_l, &mut node_box_l, next_index, depth + 1, stats);
        } else {
            stats.update_leaf(depth + 1, 0);
        }
        if nr > 0 {
            self.subdivide(right + 1, right_orig, temp_tree, &mut grid_box_r, &mut node_box_r, next_index + 3, depth + 1, stats);
        } else {
            stats.update_leaf(depth + 1, 0);
        }
    }
}

impl AccelerationStructure for BoundingIntervalHierarchy {
    fn build(&mut self, primitives: Arc<dyn PrimitiveList>) {
        self.primitives = Some(primitives.clone());
        let n = primitives.get_num_primitives();
        UI::print_detailed(Module::ACCEL, "Getting bounding box ...");
        let Some(bounds) = primitives.get_world_bounds(None) else {
            self.bounds = None;
            self.tree.clear();
            self.objects.clear();
            return;
        };
        self.bounds = Some(bounds.clone());
        self.objects = (0..n).collect();
        UI::print_detailed(Module::ACCEL, "Creating tree ...");
        let initial_size = 3 * (2 * 6 * n + 1) as usize;
        let mut temp_tree = IntArray::with_capacity((initial_size + 3) / 4);
        let mut stats = BuildStats::new();
        let mut timer = Timer::new();
        timer.start();
        self.build_hierarchy(&mut temp_tree, &mut stats, &bounds);
        timer.end();
        UI::print_detailed(Module::ACCEL, "Trimming tree ...");
        self.tree = temp_tree.trim();
        stats.print_stats();
        UI::print_detailed(Module::ACCEL, format!("  * Creation time:  {}", timer));
        UI::print_detailed(Module::ACCEL, format!("  * Usage of init:  {:6.2}%", 100.0 * self.tree.len() as f32 / initial_size as f32));
        UI::print_detailed(Module::ACCEL, format!("  * Tree memory:    {}", Memory::sizeof_i32_vec(&self.tree)));
        UI::print_detailed(Module::ACCEL, format!("  * Indices memory: {}", Memory::sizeof_i32_vec(&self.objects)));
    }

    fn intersect(&self, r: &mut Ray, state: &mut IntersectionState) {
        const AXIS_Y: i32 = 1 << 30;
        const AXIS_Z: i32 = 2 << 30;
        const LEAF: i32 = 3 << 30;
        const BVH2_X: i32 = 1 << 29;
        const BVH2_Y: i32 = 3 << 29;
        const BVH2_Z: i32 = 5 << 29;

        let (Some(bounds), Some(prims)) = (self.bounds.as_ref(), self.primitives.as_ref()) else {
            return;
        };
        let mut interval_min = r.get_min();
        let mut interval_max = r.get_max();

        // AABB test
        let org_x = r.ox;
        let dir_x = r.dx;
        let inv_dir_x = 1.0 / dir_x;
        let mut t1 = (bounds.minimum().x - org_x) * inv_dir_x;
        let mut t2 = (bounds.maximum().x - org_x) * inv_dir_x;
        if inv_dir_x > 0.0 {
            if t1 > interval_min { interval_min = t1; }
            if t2 < interval_max { interval_max = t2; }
        } else {
            if t2 > interval_min { interval_min = t2; }
            if t1 < interval_max { interval_max = t1; }
        }
        if interval_min > interval_max { return; }

        let org_y = r.oy;
        let dir_y = r.dy;
        let inv_dir_y = 1.0 / dir_y;
        t1 = (bounds.minimum().y - org_y) * inv_dir_y;
        t2 = (bounds.maximum().y - org_y) * inv_dir_y;
        if inv_dir_y > 0.0 {
            if t1 > interval_min { interval_min = t1; }
            if t2 < interval_max { interval_max = t2; }
        } else {
            if t2 > interval_min { interval_min = t2; }
            if t1 < interval_max { interval_max = t1; }
        }
        if interval_min > interval_max { return; }

        let org_z = r.oz;
        let dir_z = r.dz;
        let inv_dir_z = 1.0 / dir_z;
        t1 = (bounds.minimum().z - org_z) * inv_dir_z;
        t2 = (bounds.maximum().z - org_z) * inv_dir_z;
        if inv_dir_z > 0.0 {
            if t1 > interval_min { interval_min = t1; }
            if t2 < interval_max { interval_max = t2; }
        } else {
            if t2 > interval_min { interval_min = t2; }
            if t1 < interval_max { interval_max = t1; }
        }
        if interval_min > interval_max { return; }

        // traversal
        // Ported from Java BoundingIntervalHierarchy.intersect() to match the tree encoding
        // used by this file (axis bits in (7<<29), clip values at node+1/node+2, child offsets
        // stored in the low bits).
        let mut stack = [crate::core::StackNode::default(); 64];
        let mut stack_pos: usize = 0;
        let mut node: i32 = 0;

        // Compute custom offsets from direction sign bit.
        let mut offset_x_front = (dir_x.to_bits() >> 31) as usize;
        let mut offset_y_front = (dir_y.to_bits() >> 31) as usize;
        let mut offset_z_front = (dir_z.to_bits() >> 31) as usize;
        let offset_x_back = offset_x_front ^ 1;
        let offset_y_back = offset_y_front ^ 1;
        let offset_z_back = offset_z_front ^ 1;

        let offset_x_front3 = offset_x_front * 3;
        let offset_y_front3 = offset_y_front * 3;
        let offset_z_front3 = offset_z_front * 3;
        let offset_x_back3 = offset_x_back * 3;
        let offset_y_back3 = offset_y_back * 3;
        let offset_z_back3 = offset_z_back * 3;

        // Avoid always adding 1 during the inner loop.
        offset_x_front += 1;
        offset_y_front += 1;
        offset_z_front += 1;
        let offset_x_back = offset_x_back + 1;
        let offset_y_back = offset_y_back + 1;
        let offset_z_back = offset_z_back + 1;

        'outer: loop {
            // traversal down
            'pushloop: loop {
                let tn = self.tree[node as usize];
                let axis = tn & (7 << 29);
                let mut offset = tn & !(7 << 29);
                match axis {
                    0 => {
                        // x axis
                        let tf = (f32::from_bits(self.tree[node as usize + offset_x_front] as u32) - org_x) * inv_dir_x;
                        let tb = (f32::from_bits(self.tree[node as usize + offset_x_back] as u32) - org_x) * inv_dir_x;
                        // ray passes between clip zones
                        if tf < interval_min && tb > interval_max {
                            break 'pushloop;
                        }
                        let back = offset + offset_x_back3 as i32;
                        node = back;
                        // ray passes through far node only
                        if tf < interval_min {
                            interval_min = if tb >= interval_min { tb } else { interval_min };
                            continue 'pushloop;
                        }
                        node = offset + offset_x_front3 as i32; // front
                        // ray passes through near node only
                        if tb > interval_max {
                            interval_max = if tf <= interval_max { tf } else { interval_max };
                            continue 'pushloop;
                        }
                        // ray passes through both nodes
                        if stack_pos >= stack.len() {
                            return;
                        }
                        stack[stack_pos] = crate::core::StackNode { node: back, near: if tb >= interval_min { tb } else { interval_min }, far: interval_max };
                        stack_pos += 1;
                        interval_max = if tf <= interval_max { tf } else { interval_max };
                        continue 'pushloop;
                    }
                    AXIS_Y => {
                        // y axis
                        let tf = (f32::from_bits(self.tree[node as usize + offset_y_front] as u32) - org_y) * inv_dir_y;
                        let tb = (f32::from_bits(self.tree[node as usize + offset_y_back] as u32) - org_y) * inv_dir_y;
                        if tf < interval_min && tb > interval_max {
                            break 'pushloop;
                        }
                        let back = offset + offset_y_back3 as i32;
                        node = back;
                        if tf < interval_min {
                            interval_min = if tb >= interval_min { tb } else { interval_min };
                            continue 'pushloop;
                        }
                        node = offset + offset_y_front3 as i32;
                        if tb > interval_max {
                            interval_max = if tf <= interval_max { tf } else { interval_max };
                            continue 'pushloop;
                        }
                        if stack_pos >= stack.len() {
                            return;
                        }
                        stack[stack_pos] = crate::core::StackNode { node: back, near: if tb >= interval_min { tb } else { interval_min }, far: interval_max };
                        stack_pos += 1;
                        interval_max = if tf <= interval_max { tf } else { interval_max };
                        continue 'pushloop;
                    }
                    AXIS_Z => {
                        // z axis
                        let tf = (f32::from_bits(self.tree[node as usize + offset_z_front] as u32) - org_z) * inv_dir_z;
                        let tb = (f32::from_bits(self.tree[node as usize + offset_z_back] as u32) - org_z) * inv_dir_z;
                        if tf < interval_min && tb > interval_max {
                            break 'pushloop;
                        }
                        let back = offset + offset_z_back3 as i32;
                        node = back;
                        if tf < interval_min {
                            interval_min = if tb >= interval_min { tb } else { interval_min };
                            continue 'pushloop;
                        }
                        node = offset + offset_z_front3 as i32;
                        if tb > interval_max {
                            interval_max = if tf <= interval_max { tf } else { interval_max };
                            continue 'pushloop;
                        }
                        if stack_pos >= stack.len() {
                            return;
                        }
                        stack[stack_pos] = crate::core::StackNode { node: back, near: if tb >= interval_min { tb } else { interval_min }, far: interval_max };
                        stack_pos += 1;
                        interval_max = if tf <= interval_max { tf } else { interval_max };
                        continue 'pushloop;
                    }
                    LEAF => {
                        // leaf - test some objects
                        let n = self.tree[node as usize + 1];
                        let mut remaining = n;
                        while remaining > 0 {
                            prims.intersect_primitive(r, self.objects[offset as usize], state);
                            remaining -= 1;
                            offset += 1;
                        }
                        break 'pushloop;
                    }
                    BVH2_X => {
                        // BVH2 node (x)
                        let tf = (f32::from_bits(self.tree[node as usize + offset_x_front] as u32) - org_x) * inv_dir_x;
                        let tb = (f32::from_bits(self.tree[node as usize + offset_x_back] as u32) - org_x) * inv_dir_x;
                        node = offset;
                        interval_min = if tf >= interval_min { tf } else { interval_min };
                        interval_max = if tb <= interval_max { tb } else { interval_max };
                        if interval_min > interval_max {
                            break 'pushloop;
                        }
                        continue 'pushloop;
                    }
                    BVH2_Y => {
                        // BVH2 node (y)
                        let tf = (f32::from_bits(self.tree[node as usize + offset_y_front] as u32) - org_y) * inv_dir_y;
                        let tb = (f32::from_bits(self.tree[node as usize + offset_y_back] as u32) - org_y) * inv_dir_y;
                        node = offset;
                        interval_min = if tf >= interval_min { tf } else { interval_min };
                        interval_max = if tb <= interval_max { tb } else { interval_max };
                        if interval_min > interval_max {
                            break 'pushloop;
                        }
                        continue 'pushloop;
                    }
                    BVH2_Z => {
                        // BVH2 node (z)
                        let tf = (f32::from_bits(self.tree[node as usize + offset_z_front] as u32) - org_z) * inv_dir_z;
                        let tb = (f32::from_bits(self.tree[node as usize + offset_z_back] as u32) - org_z) * inv_dir_z;
                        node = offset;
                        interval_min = if tf >= interval_min { tf } else { interval_min };
                        interval_max = if tb <= interval_max { tb } else { interval_max };
                        if interval_min > interval_max {
                            break 'pushloop;
                        }
                        continue 'pushloop;
                    }
                    _ => return,
                }
            }

            // pop back up
            loop {
                if stack_pos == 0 {
                    break 'outer;
                }
                stack_pos -= 1;
                interval_min = stack[stack_pos].near;
                if r.get_max() < interval_min {
                    continue;
                }
                node = stack[stack_pos].node;
                interval_max = stack[stack_pos].far;
                continue 'outer;
            }
        }
    }
}
