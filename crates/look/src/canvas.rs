//! Drawing without a layer: what comes out is a picture that is sent to another program.

use alovira::wgpu::{Gpu, Renderer, read_pixels, wgpu};
use alovira::{Color, Embedded, Power, TextStyle, Theme, Ui};

use crate::text::measure;

/// Blue, green, red and opacity, so that a picture is what Wayland calls ARGB8888.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

pub struct Canvas {
    gpu: Gpu,
    ui: Embedded,
}

/// Row by row: blue, green, red and opacity, with which the colors are multiplied.
#[derive(Debug)]
pub struct Image {
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
}

impl Canvas {
    pub fn new(theme: Theme) -> Result<Self, String> {
        let gpu = pollster::block_on(Gpu::without_window(Power::Low)).map_err(|error| error.to_string())?;
        let mut ui = Embedded::new(&gpu.device, &gpu.queue, FORMAT);
        ui.renderer = Renderer::see_through(&gpu.device, &gpu.queue, FORMAT);
        // Each picture is another one, and not the next one of the same.
        ui.renderer.full_redraw = true;
        ui.ctx.clear = Color::TRANSPARENT;
        ui.ctx.theme = theme;
        Ok(Self { gpu, ui })
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.ui.ctx.theme = theme;
    }

    /// How wide a text is in one line.
    pub fn width_of(&mut self, text: &str, style: &TextStyle) -> f32 {
        measure(&mut self.ui.ctx.text, text, style).size.x
    }

    /// A picture of this size in points, or nothing when the graphics card has failed.
    pub fn draw(&mut self, (width, height): (u32, u32), scale: f32, mut program: impl FnMut(&mut Ui)) -> Option<Image> {
        let pixels = |points: u32| ((points as f32 * scale).round() as u32).max(1);
        let size = (pixels(width), pixels(height));
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let target = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.ui.draw(&target, size, scale, &mut |ui: &mut Ui| program(ui));
        let pixels = read_pixels(&self.gpu.device, &self.gpu.queue, &texture)?;
        Some(Image { pixels, size })
    }
}
