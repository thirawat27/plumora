//! The graphics card, and what draws a layer with it.

use alovira::wgpu::{Gpu, Renderer, wgpu};
use alovira::{Color, Embedded, Painted, Power, Theme, Ui};
use plumora_surface::Target;

/// One card for all layers of a program. It is looked for when the first one opens.
pub(crate) struct Graphics {
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
}

impl Graphics {
    pub(crate) fn new() -> Self {
        Self { instance: Gpu::quick_instance(), gpu: None }
    }

    /// What draws into a layer of so many pixels.
    pub(crate) fn view(&mut self, target: Target, size: (u32, u32), theme: Theme) -> Result<View, String> {
        let surface = self.instance.create_surface(target).map_err(|error| error.to_string())?;
        let gpu = match self.gpu.take() {
            Some(gpu) => gpu,
            None => pollster::block_on(Gpu::for_surface(&self.instance, &surface, Power::Low, None))
                .map_err(|error| error.to_string())?,
        };
        let view = View::new(&gpu, surface, size, theme);
        self.gpu = Some(gpu);
        view
    }
}

pub(crate) struct View {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub(crate) ui: Embedded,
}

impl View {
    fn new(
        gpu: &Gpu,
        surface: wgpu::Surface<'static>,
        (width, height): (u32, u32),
        theme: Theme,
    ) -> Result<Self, String> {
        let able = surface.get_capabilities(&gpu.adapter);
        let mut config =
            surface.get_default_config(&gpu.adapter, width, height).ok_or("the card cannot draw into a layer")?;
        // Alovira mixes colors as they are, so the target must not convert them.
        let plain = config.format.remove_srgb_suffix();
        if able.formats.contains(&plain) {
            config.format = plain;
        }
        // Each picture waits for the word of the window manager. The card must not wait once more: it would never end
        // on a screen that is off.
        if able.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            config.present_mode = wgpu::PresentMode::Mailbox;
        }
        let see_through = gpu.see_through_mode(&surface);
        config.alpha_mode = see_through.unwrap_or(config.alpha_mode);
        surface.configure(&gpu.device, &config);

        let mut ui = Embedded::new(&gpu.device, &gpu.queue, config.format);
        ui.ctx.theme = theme;
        if see_through.is_some() {
            ui.renderer = Renderer::see_through(&gpu.device, &gpu.queue, config.format);
            ui.ctx.clear = Color::TRANSPARENT;
        }
        Ok(Self { surface, config, device: gpu.device.clone(), queue: gpu.queue.clone(), ui })
    }

    pub(crate) fn resize(&mut self, (width, height): (u32, u32)) {
        if (self.config.width, self.config.height) != (width, height) {
            (self.config.width, self.config.height) = (width, height);
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Draws and shows a picture. `before` runs right before it is shown. Nothing is shown when the surface was
    /// not ready, also not for a second time.
    pub(crate) fn draw(
        &mut self,
        scale: f32,
        mut program: impl FnMut(&mut Ui),
        before: impl FnOnce(),
    ) -> Option<Painted> {
        let shown = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(shown) => shown,
            _ => {
                self.surface.configure(&self.device, &self.config);
                match self.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(shown) | wgpu::CurrentSurfaceTexture::Suboptimal(shown) => {
                        shown
                    }
                    _ => return None,
                }
            }
        };
        let target = shown.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let size = (self.config.width, self.config.height);
        let painted = self.ui.draw(&target, size, scale, &mut |ui: &mut Ui| program(ui));
        before();
        self.queue.present(shown);
        Some(painted)
    }
}
