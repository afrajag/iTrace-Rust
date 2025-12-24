use itrace::core::bucket::{BucketOrder, RowBucketOrder, ColumnBucketOrder};
use itrace::plugin_registry::PluginRegistry;
use itrace::core::{Options, Scene, BucketRenderer, ImageSampler};
use itrace::core::display::buffer_display::BufferDisplay;
use itrace::core::display::Display;
use itrace::image::Color;

#[test]
fn row_bucket_sequence_matches_expectation() {
    let order = RowBucketOrder;
    let seq = order.get_bucket_sequence(3, 2, &Options::default());
    assert_eq!(seq, vec![(0, 0), (1, 0), (2, 0), (2, 1), (1, 1), (0, 1)]);
}

#[test]
fn column_bucket_sequence_matches_expectation() {
    let order = ColumnBucketOrder;
    let seq = order.get_bucket_sequence(2, 3, &Options::default());
    assert_eq!(seq, vec![(0, 0), (0, 1), (0, 2), (1, 2), (1, 1), (1, 0)]);
}

#[test]
fn inverse_factory_reverses_sequence() {
    let seq_row: Vec<_> = RowBucketOrder.get_bucket_sequence(2, 2, &Options::default());
    let seq_inv: Vec<_> = PluginRegistry::create_bucket_order("inverse row").unwrap().get_bucket_sequence(2, 2, &Options::default());
    let seq_rev: Vec<_> = PluginRegistry::create_bucket_order("reverse row").unwrap().get_bucket_sequence(2, 2, &Options::default());
    assert_eq!(seq_inv, seq_row.iter().rev().cloned().collect::<Vec<_>>());
    assert_eq!(seq_rev, seq_inv);
}

#[test]
fn hilbert_order_covers_all_buckets() {
    let seq = PluginRegistry::create_bucket_order("hilbert").unwrap().get_bucket_sequence(4, 3, &Options::default());
    assert_eq!(seq.len(), 12);
    // All unique
    let mut sorted = seq.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 12);
}

#[test]
fn bucket_renderer_prepares_and_renders_without_scene() {
    let mut renderer = BucketRenderer::default();
    let options = Options::default();
    let scene = Scene::default();
    assert!(renderer.prepare(&options, &scene, 64, 32));
    let mut display = BufferDisplay::new(64, 32);
    renderer.render(&mut display);
}

struct CountingDisplay {
    pub prepare_calls: Vec<(i32, i32, i32, i32, i32)>,
}

impl CountingDisplay {
    fn new() -> Self { Self { prepare_calls: Vec::new() } }
}

impl Display for CountingDisplay {
    fn image_begin(&mut self, _width: i32, _height: i32, _bucket_size: i32) {}
    fn image_prepare(&mut self, x: i32, y: i32, w: i32, h: i32, id: i32) {
        self.prepare_calls.push((x, y, w, h, id));
    }
    fn image_update(&mut self, _x: i32, _y: i32, _width: i32, _height: i32, _data: &[Color], _alpha: &[f32]) {}
    fn image_fill(&mut self, _x: i32, _y: i32, _width: i32, _height: i32, _color: Color, _alpha: f32) {}
    fn image_end(&mut self) {}
}

#[test]
fn bucket_renderer_clamps_bucket_size() {
    let mut renderer = BucketRenderer::default();
    let mut options = Options::default();
    options.list.add_integer("bucket.size", 4); // smaller than allowed minimum
    let scene = Scene::default();
    assert!(renderer.prepare(&options, &scene, 32, 32));
    let mut display = CountingDisplay::new();
    renderer.render(&mut display);
    // With clamp to 16, a 32x32 image should need 4 buckets.
    assert_eq!(display.prepare_calls.len(), 4);
}
