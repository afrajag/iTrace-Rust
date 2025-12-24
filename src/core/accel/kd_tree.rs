use std::sync::Arc;

use crate::core::{AccelerationStructure, IntersectionState, PrimitiveList, StackNode};
use crate::core::ray::Ray;
use crate::math::BoundingBox;
use crate::system::{Memory, Timer, UI, Module};
use crate::util::IntArray;

pub struct KDTree {
    tree: Vec<i32>,
    primitives: Vec<i32>,
    primitive_list: Option<Arc<dyn PrimitiveList>>,
    bounds: Option<BoundingBox>,
    max_prims: i32,
}

impl Default for KDTree {
    fn default() -> Self {
        Self {
            tree: Vec::new(),
            primitives: Vec::new(),
            primitive_list: None,
            bounds: None,
            max_prims: 0,
        }
    }
}

impl KDTree {
    pub fn new(max_prims: i32) -> Self {
        Self { max_prims, ..Default::default() }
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
        }
    }

    fn update_inner(&mut self) { self.num_nodes += 1; }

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
        UI::print_detailed(Module::ACCEL, "KDTree stats:");
        UI::print_detailed(Module::ACCEL, format!("  * Nodes:          {}", self.num_nodes));
        UI::print_detailed(Module::ACCEL, format!("  * Leaves:         {}", self.num_leaves));
        UI::print_detailed(Module::ACCEL, format!("  * Objects: min    {}", self.min_objects));
        UI::print_detailed(Module::ACCEL, format!("             avg    {:.2}", self.sum_objects as f32 / self.num_leaves as f32));
        UI::print_detailed(Module::ACCEL, format!("           avg(n>0) {:.2}", self.sum_objects as f32 / (self.num_leaves - self.num_leaves0).max(1) as f32));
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
    }
}

struct BuildTask {
    splits: Vec<u64>,
    num_objects: i32,
    n: usize,
}

impl BuildTask {
    fn new(num_objects: i32) -> Self {
        Self { splits: vec![0; (6 * num_objects) as usize], num_objects, n: 0 }
    }

    fn with_size(num_objects: i32) -> Self {
        Self::new(num_objects)
    }
}

impl AccelerationStructure for KDTree {
    fn build(&mut self, primitives: Arc<dyn PrimitiveList>) {
        UI::print_detailed(Module::ACCEL, "KDTree settings");
        UI::print_detailed(Module::ACCEL, format!("  * Max Leaf Size:  {}", self.max_prims));
        UI::print_detailed(Module::ACCEL, format!("  * Max Depth:      {}", Self::MAX_DEPTH));
        UI::print_detailed(Module::ACCEL, format!("  * Traversal cost: {:.2}", Self::TRAVERSAL_COST));
        UI::print_detailed(Module::ACCEL, format!("  * Intersect cost: {:.2}", Self::INTERSECT_COST));
        UI::print_detailed(Module::ACCEL, format!("  * Empty bonus:    {:.2}", Self::EMPTY_BONUS));
        UI::print_detailed(Module::ACCEL, "  * Dump leaves:    disabled");
        let mut total = Timer::new();
        total.start();
        self.primitive_list = Some(primitives.clone());
        let Some(bounds) = primitives.get_world_bounds(None) else {
            self.bounds = None;
            return;
        };
        self.bounds = Some(bounds.clone());
        let n_prim = primitives.get_num_primitives();
        let mut task = BuildTask::new(n_prim);
        let mut prepare = Timer::new();
        prepare.start();
        let mut n_splits = 0usize;
        for i in 0..n_prim {
            for axis in 0..3 {
                let ls = primitives.get_primitive_bound(i, 2 * axis + 0);
                let rs = primitives.get_primitive_bound(i, 2 * axis + 1);
                if (ls - rs).abs() < f32::EPSILON {
                    task.splits[n_splits] = Self::pack(ls, Self::PLANAR, axis, i);
                    n_splits += 1;
                } else {
                    task.splits[n_splits + 0] = Self::pack(ls, Self::OPENED, axis, i);
                    task.splits[n_splits + 1] = Self::pack(rs, Self::CLOSED, axis, i);
                    n_splits += 2;
                }
            }
        }
        task.n = n_splits;
        prepare.end();

        let mut t = Timer::new();
        let mut temp_tree = IntArray::new();
        let mut temp_list = IntArray::new();
        temp_tree.add(0);
        temp_tree.add(1);
        t.start();

        let mut sorting = Timer::new();
        sorting.start();
        Self::radix12(&mut task.splits[..task.n], task.n);
        sorting.end();

        let mut stats = BuildStats::new();
        // Scratch table used during splitting. The split encoding stores global primitive indices,
        // so the table must be sized for the full primitive count (and reused across recursion).
        let mut lr_scratch = vec![0u8; ((n_prim + 3) / 4) as usize];
        self.build_tree(
            bounds.minimum().x,
            bounds.maximum().x,
            bounds.minimum().y,
            bounds.maximum().y,
            bounds.minimum().z,
            bounds.maximum().z,
            task,
            1,
            &mut temp_tree,
            0,
            &mut temp_list,
            &mut stats,
            &mut lr_scratch,
        );
        t.end();

        self.tree = temp_tree.trim();
        self.primitives = temp_list.trim();
        total.end();

        stats.print_stats();
        UI::print_detailed(Module::ACCEL, format!("  * Node memory:    {}", Memory::sizeof_i32_vec(&self.tree)));
        UI::print_detailed(Module::ACCEL, format!("  * Object memory:  {}", Memory::sizeof_i32_vec(&self.primitives)));
        UI::print_detailed(Module::ACCEL, format!("  * Prepare time:   {}", prepare));
        UI::print_detailed(Module::ACCEL, format!("  * Sorting time:   {}", sorting));
        UI::print_detailed(Module::ACCEL, format!("  * Tree creation:  {}", t));
        UI::print_detailed(Module::ACCEL, format!("  * Build time:     {}", total));
    }

    fn intersect(&self, r: &mut Ray, state: &mut IntersectionState) {
        let (Some(bounds), Some(prims)) = (self.bounds.as_ref(), self.primitive_list.as_ref()) else {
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

        let offset_x_front = ((dir_x.to_bits() & (1 << 31)) >> 30) as usize;
        let offset_y_front = ((dir_y.to_bits() & (1 << 31)) >> 30) as usize;
        let offset_z_front = ((dir_z.to_bits() & (1 << 31)) >> 30) as usize;
        let offset_x_back = offset_x_front ^ 2;
        let offset_y_back = offset_y_front ^ 2;
        let offset_z_back = offset_z_front ^ 2;

        let mut stack = [StackNode::default(); 64];
        let mut stack_pos = 0usize;
        let mut node: usize = 0;

        loop {
            let tn = self.tree[node];
            let axis = tn & (3 << 30);
            let offset = (tn & !(3 << 30)) as usize;
            match axis {
                0 => {
                    let d = (f32::from_bits(self.tree[node + 1] as u32) - org_x) * inv_dir_x;
                    let back = offset + offset_x_back;
                    node = back;
                    if d < interval_min { continue; }
                    node = offset + offset_x_front;
                    if d > interval_max { continue; }
                    stack[stack_pos] = StackNode { node: back as i32, near: if d >= interval_min { d } else { interval_min }, far: interval_max };
                    stack_pos += 1;
                    interval_max = interval_max.min(d);
                    continue;
                }
                Self::AXIS_Y => {
                    let d = (f32::from_bits(self.tree[node + 1] as u32) - org_y) * inv_dir_y;
                    let back = offset + offset_y_back;
                    node = back;
                    if d < interval_min { continue; }
                    node = offset + offset_y_front;
                    if d > interval_max { continue; }
                    stack[stack_pos] = StackNode { node: back as i32, near: if d >= interval_min { d } else { interval_min }, far: interval_max };
                    stack_pos += 1;
                    interval_max = interval_max.min(d);
                    continue;
                }
                Self::AXIS_Z => {
                    let d = (f32::from_bits(self.tree[node + 1] as u32) - org_z) * inv_dir_z;
                    let back = offset + offset_z_back;
                    node = back;
                    if d < interval_min { continue; }
                    node = offset + offset_z_front;
                    if d > interval_max { continue; }
                    stack[stack_pos] = StackNode { node: back as i32, near: if d >= interval_min { d } else { interval_min }, far: interval_max };
                    stack_pos += 1;
                    interval_max = interval_max.min(d);
                    continue;
                }
                _ => {
                    let mut n = self.tree[node + 1];
                    let mut idx = offset;
                    while n > 0 {
                        prims.intersect_primitive(r, self.primitives[idx] as i32, state);
                        n -= 1;
                        idx += 1;
                    }
                    if r.get_max() < interval_max { return; }
                    loop {
                        if stack_pos == 0 { return; }
                        stack_pos -= 1;
                        interval_min = stack[stack_pos].near;
                        if r.get_max() < interval_min { continue; }
                        node = stack[stack_pos].node as usize;
                        interval_max = stack[stack_pos].far;
                        break;
                    }
                }
            }
        }
    }
}

impl KDTree {
    const INTERSECT_COST: f32 = 0.5;
    const TRAVERSAL_COST: f32 = 1.0;
    const EMPTY_BONUS: f32 = 0.2;
    const MAX_DEPTH: i32 = 64;
    const AXIS_Y: i32 = 1 << 30;
    const AXIS_Z: i32 = 2 << 30;
    const CLOSED: u64 = 0 << 30;
    const PLANAR: u64 = 1 << 30;
    const OPENED: u64 = 2 << 30;
    const TYPE_MASK: u64 = 3 << 30;

    fn pack(split: f32, split_type: u64, axis: i32, object: i32) -> u64 {
        let f = split.to_bits() as i32;
        let top = f ^ ((f >> 31) | 0x8000_0000u32 as i32);
        let mut p = ((top as u64) & 0xFFFF_FFFF) << 32;
        p |= split_type;
        p |= ((axis as u64) & 0x3) << 28;
        p |= (object as u64) & 0x0FFF_FFFF;
        p
    }

    fn unpack_object(p: u64) -> i32 { (p & 0x0FFF_FFFF) as i32 }
    fn unpack_axis(p: u64) -> usize { ((p >> 28) & 3) as usize }
    fn unpack_split_type(p: u64) -> u64 { p & Self::TYPE_MASK }
    fn unpack_split(p: u64) -> f32 {
        let f = ((p >> 32) & 0xFFFF_FFFF) as u32;
        let m = (((f >> 31) as i32 - 1) | 0x8000_0000u32 as i32) as u32;
        f32::from_bits(f ^ m)
    }

    fn radix12(splits: &mut [u64], n: usize) {
        let mut hist = vec![0i32; 2048];
        let mut sorted = vec![0u64; n];
        for &pi in splits.iter().take(n) {
            hist[0x000 + (((pi >> 28) & 0x1FF) as usize)] += 1;
            hist[0x200 + (((pi >> 37) & 0x1FF) as usize)] += 1;
            hist[0x400 + (((pi >> 46) & 0x1FF) as usize)] += 1;
            hist[0x600 + (((pi >> 55) & 0x1FF) as usize)] += 1;
        }

        let mut sum0 = 0; let mut sum1 = 0; let mut sum2 = 0; let mut sum3 = 0;
        for i in 0..512 {
            let tsum = hist[0x000 + i] + sum0; hist[0x000 + i] = sum0 - 1; sum0 = tsum;
            let tsum = hist[0x200 + i] + sum1; hist[0x200 + i] = sum1 - 1; sum1 = tsum;
            let tsum = hist[0x400 + i] + sum2; hist[0x400 + i] = sum2 - 1; sum2 = tsum;
            let tsum = hist[0x600 + i] + sum3; hist[0x600 + i] = sum3 - 1; sum3 = tsum;
        }

        for i in 0..n {
            let pi = splits[i]; let pos = ((pi >> 28) & 0x1FF) as usize; hist[0x000 + pos] += 1; sorted[hist[0x000 + pos] as usize] = pi;
        }
        for i in 0..n {
            let pi = sorted[i]; let pos = ((pi >> 37) & 0x1FF) as usize; hist[0x200 + pos] += 1; splits[hist[0x200 + pos] as usize] = pi;
        }
        for i in 0..n {
            let pi = splits[i]; let pos = ((pi >> 46) & 0x1FF) as usize; hist[0x400 + pos] += 1; sorted[hist[0x400 + pos] as usize] = pi;
        }
        for i in 0..n {
            let pi = sorted[i]; let pos = ((pi >> 55) & 0x1FF) as usize; hist[0x600 + pos] += 1; splits[hist[0x600 + pos] as usize] = pi;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_tree(
        &mut self,
        min_x: f32,
        max_x: f32,
        min_y: f32,
        max_y: f32,
        min_z: f32,
        max_z: f32,
        mut task: BuildTask,
        depth: i32,
        temp_tree: &mut IntArray,
        offset: usize,
        temp_list: &mut IntArray,
        stats: &mut BuildStats,
        lr_scratch: &mut [u8],
    ) {
        if task.num_objects > self.max_prims && depth < Self::MAX_DEPTH {
            let dx = max_x - min_x;
            let dy = max_y - min_y;
            let dz = max_z - min_z;
            let mut best_cost = Self::INTERSECT_COST * task.num_objects as f32;
            let mut best_axis = -1;
            let mut best_offset_start = 0usize;
            let mut best_offset_end = 0usize;
            let mut best_split = 0.0f32;
            let mut best_planar_left = false;
            let mut bnl = 0;
            let mut bnr = 0;
            let area = dx * dy + dy * dz + dz * dx;
            let isect_cost = Self::INTERSECT_COST / area;
            let mut nl = [0, 0, 0];
            let mut nr = [task.num_objects, task.num_objects, task.num_objects];
            let dp = [dy * dz, dz * dx, dx * dy];
            let ds = [dy + dz, dz + dx, dx + dy];
            let node_min = [min_x, min_y, min_z];
            let node_max = [max_x, max_y, max_z];
            let n_splits = task.n;
            let splits = &mut task.splits;

            let mut i = 0usize;
            while i < n_splits {
                let ptr = splits[i];
                let split = Self::unpack_split(ptr);
                let axis = Self::unpack_axis(ptr);
                let current_offset = i;
                let mut p_closed = 0;
                let mut p_planar = 0;
                let mut p_opened = 0;
                let ptr_masked = ptr & (!Self::TYPE_MASK & 0xFFFF_FFFF_F000_0000);
                let ptr_closed = ptr_masked | Self::CLOSED;
                let ptr_planar = ptr_masked | Self::PLANAR;
                let ptr_opened = ptr_masked | Self::OPENED;
                while i < n_splits && (splits[i] & 0xFFFF_FFFF_F000_0000) == ptr_closed {
                    let obj = Self::unpack_object(splits[i]);
                    lr_scratch[(obj >> 2) as usize] = 0;
                    p_closed += 1;
                    i += 1;
                }
                while i < n_splits && (splits[i] & 0xFFFF_FFFF_F000_0000) == ptr_planar {
                    let obj = Self::unpack_object(splits[i]);
                    lr_scratch[(obj >> 2) as usize] = 0;
                    p_planar += 1;
                    i += 1;
                }
                while i < n_splits && (splits[i] & 0xFFFF_FFFF_F000_0000) == ptr_opened {
                    let obj = Self::unpack_object(splits[i]);
                    lr_scratch[(obj >> 2) as usize] = 0;
                    p_opened += 1;
                    i += 1;
                }
                nr[axis] -= p_planar + p_closed;
                if split >= node_min[axis] && split <= node_max[axis] {
                    let dl = split - node_min[axis];
                    let dr = node_max[axis] - split;
                    let lp = dp[axis] + dl * ds[axis];
                    let rp = dp[axis] + dr * ds[axis];
                    let planar_left = dl < dr;
                    let num_left = nl[axis] + if planar_left { p_planar } else { 0 };
                    let num_right = nr[axis] + if planar_left { 0 } else { p_planar };
                    let eb = if (num_left == 0 && dl > 0.0) || (num_right == 0 && dr > 0.0) { Self::EMPTY_BONUS } else { 0.0 };
                    let cost = Self::TRAVERSAL_COST + isect_cost * (1.0 - eb) * (lp * num_left as f32 + rp * num_right as f32);
                    if cost < best_cost {
                        best_cost = cost;
                        best_axis = axis as i32;
                        best_split = split;
                        best_offset_start = current_offset;
                        best_offset_end = i;
                        bnl = num_left;
                        bnr = num_right;
                        best_planar_left = planar_left;
                    }
                }
                nl[axis] += p_opened + p_planar;
            }

            if best_axis != -1 {
                let mut task_l = BuildTask::with_size(bnl);
                let mut task_r = BuildTask::with_size(bnr);

                // lr_scratch is a shared scratch buffer; the scans above have reset the entries
                // for all objects present in this task.

                for idx in 0..best_offset_start {
                    let ptr = splits[idx];
                    if Self::unpack_axis(ptr) == best_axis as usize {
                        if Self::unpack_split_type(ptr) != Self::CLOSED {
                            let obj = Self::unpack_object(ptr);
                            let byte_idx = (obj >> 2) as usize;
                            let bit = 1 << ((obj & 3) << 1);
                            lr_scratch[byte_idx] |= bit;
                        }
                    }
                }
                for idx in best_offset_start..best_offset_end {
                    let ptr = splits[idx];
                    if Self::unpack_split_type(ptr) == Self::PLANAR {
                        let obj = Self::unpack_object(ptr);
                        let byte_idx = (obj >> 2) as usize;
                        let bit = 1 << ((obj & 3) << 1);
                        if best_planar_left { lr_scratch[byte_idx] |= bit; } else { lr_scratch[byte_idx] |= bit << 1; }
                    }
                }
                for idx in best_offset_end..n_splits {
                    let ptr = splits[idx];
                    if Self::unpack_axis(ptr) == best_axis as usize {
                        if Self::unpack_split_type(ptr) != Self::OPENED {
                            let obj = Self::unpack_object(ptr);
                            let byte_idx = (obj >> 2) as usize;
                            let bit = 1 << ((obj & 3) << 1);
                            lr_scratch[byte_idx] |= bit << 1;
                        }
                    }
                }

                let splits_l = &mut task_l.splits;
                let splits_r = &mut task_r.splits;
                let mut nsl = 0usize;
                let mut nsr = 0usize;
                for &ptr in splits.iter().take(n_splits) {
                    let obj = Self::unpack_object(ptr);
                    let idx = (obj >> 2) as usize;
                    let mask = 1 << ((obj & 3) << 1);
                    if (lr_scratch[idx] & mask) != 0 { splits_l[nsl] = ptr; nsl += 1; }
                    if (lr_scratch[idx] & (mask << 1)) != 0 { splits_r[nsr] = ptr; nsr += 1; }
                }
                task_l.n = nsl;
                task_r.n = nsr;

                let next_offset = temp_tree.get_size();
                temp_tree.add(0);
                temp_tree.add(0);
                temp_tree.add(0);
                temp_tree.add(0);
                temp_tree.set(offset + 0, ((best_axis as i32) << 30) | (next_offset as i32));
                temp_tree.set(offset + 1, f32::to_bits(best_split) as i32);
                stats.update_inner();

                match best_axis {
                    0 => {
                        self.build_tree(min_x, best_split, min_y, max_y, min_z, max_z, task_l, depth + 1, temp_tree, next_offset, temp_list, stats, lr_scratch);
                        self.build_tree(best_split, max_x, min_y, max_y, min_z, max_z, task_r, depth + 1, temp_tree, next_offset + 2, temp_list, stats, lr_scratch);
                    }
                    1 => {
                        self.build_tree(min_x, max_x, min_y, best_split, min_z, max_z, task_l, depth + 1, temp_tree, next_offset, temp_list, stats, lr_scratch);
                        self.build_tree(min_x, max_x, best_split, max_y, min_z, max_z, task_r, depth + 1, temp_tree, next_offset + 2, temp_list, stats, lr_scratch);
                    }
                    2 => {
                        self.build_tree(min_x, max_x, min_y, max_y, min_z, best_split, task_l, depth + 1, temp_tree, next_offset, temp_list, stats, lr_scratch);
                        self.build_tree(min_x, max_x, min_y, max_y, best_split, max_z, task_r, depth + 1, temp_tree, next_offset + 2, temp_list, stats, lr_scratch);
                    }
                    _ => {}
                }
                return;
            }
        }

        let list_offset = temp_list.get_size();
        let mut n = 0;
        for i in 0..task.n {
            let ptr = task.splits[i];
            if Self::unpack_axis(ptr) == 0 && Self::unpack_split_type(ptr) != Self::CLOSED {
                temp_list.add(Self::unpack_object(ptr));
                n += 1;
            }
        }
        stats.update_leaf(depth, n);
        if n != task.num_objects {
            UI::print_error(Module::ACCEL, format!("Error creating leaf node - expecting {} found {}", task.num_objects, n));
        }
        temp_tree.set(offset + 0, (3 << 30) | (list_offset as i32));
        temp_tree.set(offset + 1, task.num_objects);
    }
}
