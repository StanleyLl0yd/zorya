use super::chrome_layout::{ChromeFrame, ChromeRect, clipped};
use font_kit::canvas::{Canvas, Format, RasterizationOptions};
use font_kit::family_name::FamilyName;
use font_kit::hinting::HintingOptions;
use font_kit::properties::Properties;
use font_kit::source::SystemSource;
use pathfinder_geometry::transform2d::Transform2F;
use pathfinder_geometry::vector::{Vector2F, Vector2I};
use rarog_platform_windows::{WindowsGpuDevice, WindowsGpuError, WindowsGpuSurface};

const CELL_WIDTH: u32 = 10;
const CELL_HEIGHT: u32 = 18;
const BASE: [u8; 3] = [7, 16, 59];
const PANEL: [u8; 3] = [12, 21, 80];
const ACTIVE: [u8; 3] = [111, 76, 255];
const FOCUS: [u8; 3] = [165, 140, 255];
const TEXT: [u8; 3] = [247, 242, 255];
const MUTED: [u8; 3] = [156, 154, 189];
const AMBER: [u8; 3] = [255, 189, 74];

struct ChromeFont {
    glyphs: Vec<Vec<u8>>,
}

impl ChromeFont {
    fn new() -> Result<Self, String> {
        let font = SystemSource::new()
            .select_best_match(
                &[FamilyName::Title("Consolas".into()), FamilyName::Monospace],
                &Properties::new(),
            )
            .map_err(|error| format!("browser chrome system font selection failed: {error:?}"))?
            .load()
            .map_err(|error| format!("browser chrome system font load failed: {error:?}"))?;
        let mut glyphs = Vec::with_capacity(95);
        glyphs.push(vec![0; (CELL_WIDTH * CELL_HEIGHT) as usize]);
        for byte in b'!'..=b'~' {
            let glyph = font
                .glyph_for_char(char::from(byte))
                .ok_or_else(|| "browser chrome font lacks printable ASCII".to_string())?;
            let mut canvas = Canvas::new(
                Vector2I::new(CELL_WIDTH as i32, CELL_HEIGHT as i32),
                Format::A8,
            );
            font.rasterize_glyph(
                &mut canvas,
                glyph,
                14.0,
                Transform2F::from_translation(Vector2F::new(0.0, 14.0)),
                HintingOptions::None,
                RasterizationOptions::GrayscaleAa,
            )
            .map_err(|error| format!("browser chrome glyph rasterization failed: {error:?}"))?;
            let mut pixels = Vec::with_capacity((CELL_WIDTH * CELL_HEIGHT) as usize);
            for row in 0..CELL_HEIGHT as usize {
                let start = row * canvas.stride;
                pixels.extend_from_slice(&canvas.pixels[start..start + CELL_WIDTH as usize]);
            }
            glyphs.push(pixels);
        }
        if !glyphs[(b'A' - b' ') as usize]
            .iter()
            .any(|alpha| *alpha != 0)
        {
            return Err("browser chrome font produced an empty visible glyph".into());
        }
        Ok(Self { glyphs })
    }
}

struct HeaderImage {
    width: u32,
    height: u32,
    scale: u32,
    pixels: Vec<u8>,
}

impl HeaderImage {
    fn new(frame: &ChromeFrame) -> Self {
        let width = frame.layout.width;
        let scale = frame.layout.scale;
        let height = frame.layout.header_height();
        let mut pixels = vec![0; (width * height * 4) as usize];
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[BASE[0], BASE[1], BASE[2], 255]);
        }
        Self {
            width,
            height,
            scale,
            pixels,
        }
    }

    fn pixel(&mut self, x: u32, y: u32, color: [u8; 3], alpha: u8) {
        for py in y * self.scale..(y + 1) * self.scale {
            for px in x * self.scale..(x + 1) * self.scale {
                if px >= self.width || py >= self.height {
                    continue;
                }
                let index = ((py * self.width + px) * 4) as usize;
                for (destination, source) in self.pixels[index..index + 3].iter_mut().zip(color) {
                    let opacity = u16::from(alpha);
                    *destination = ((u16::from(*destination) * (255 - opacity)
                        + u16::from(source) * opacity)
                        / 255) as u8;
                }
            }
        }
    }

    fn rect(&mut self, rect: ChromeRect, color: [u8; 3]) {
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                self.pixel(x, y, color, 255);
            }
        }
    }

    fn text(&mut self, font: &ChromeFont, x: u32, y: u32, text: &str, color: [u8; 3]) {
        for (index, byte) in text.bytes().enumerate() {
            if !(b' '..=b'~').contains(&byte) {
                continue;
            }
            let glyph = &font.glyphs[(byte - b' ') as usize];
            let left = x + index as u32 * CELL_WIDTH;
            for row in 0..CELL_HEIGHT {
                for column in 0..CELL_WIDTH {
                    let alpha = glyph[(row * CELL_WIDTH + column) as usize];
                    if alpha != 0 {
                        self.pixel(left + column, y + row, color, alpha);
                    }
                }
            }
        }
    }
}

fn paint_header(frame: &ChromeFrame, font: &ChromeFont, origin: &str) -> HeaderImage {
    let mut image = HeaderImage::new(frame);
    image.text(font, 4, 8, "Zorya", AMBER);
    for button in &frame.buttons {
        let background = if button.selected { ACTIVE } else { PANEL };
        let foreground = if button.enabled { TEXT } else { MUTED };
        image.rect(button.rect, background);
        image.text(
            font,
            button.rect.x + 5,
            button.rect.y + 5,
            &button.label,
            foreground,
        );
    }

    let address = frame.address_rect;
    let border = if frame.invalid {
        AMBER
    } else if frame.editing {
        FOCUS
    } else {
        PANEL
    };
    image.rect(address, border);
    image.rect(
        ChromeRect::new(
            address.x + 2,
            address.y + 2,
            address.width - 4,
            address.height - 4,
        ),
        BASE,
    );
    if let Some((start, end)) = frame.selection {
        image.rect(
            ChromeRect::new(
                address.x + 6 + start as u32 * CELL_WIDTH,
                address.y + 3,
                (end - start) as u32 * CELL_WIDTH,
                address.height - 6,
            ),
            ACTIVE,
        );
    }
    image.text(font, address.x + 6, address.y + 5, &frame.address, TEXT);
    if let Some(caret) = frame.caret {
        let x = address.x + 6 + caret as u32 * CELL_WIDTH;
        if x + 1 < address.x + address.width - 2 {
            image.rect(ChromeRect::new(x, address.y + 4, 1, 20), FOCUS);
        }
    }
    let status = if frame.invalid {
        "Invalid site/URL"
    } else if frame.loading {
        "Loading"
    } else if let Some(status) = frame.failure_status {
        status
    } else if frame.editing {
        "Enter URL"
    } else {
        ""
    };
    let label = if status.is_empty() {
        format!("Page: {origin}")
    } else {
        format!("{status} | Page: {origin}")
    };
    image.text(
        font,
        6,
        66,
        &clipped(
            &label,
            frame.layout.logical_width().saturating_sub(12) as usize / CELL_WIDTH as usize,
        ),
        if frame.loading || frame.invalid || frame.failure_status.is_some() {
            AMBER
        } else {
            MUTED
        },
    );
    image
}

const SHADER: &str = r#"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) index: u32) -> VertexOutput {
    let points = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0)
    );
    let point = points[index];
    var result: VertexOutput;
    result.position = vec4<f32>(point, 0.0, 1.0);
    result.uv = vec2<f32>((point.x + 1.0) * 0.5, (1.0 - point.y) * 0.5);
    return result;
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

@fragment
fn fs(input: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(source, source_sampler, input.uv);
}
"#;

pub(super) struct ChromeRenderer {
    font: ChromeFont,
    sampler: wgpu::Sampler,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    cached: Option<(ChromeFrame, String, wgpu::Texture)>,
}

impl ChromeRenderer {
    pub(super) fn new(gpu: &WindowsGpuDevice) -> Result<Self, String> {
        let sampler = gpu.device().create_sampler(&wgpu::SamplerDescriptor {
            label: Some("zorya-chrome-sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        Ok(Self {
            font: ChromeFont::new()?,
            sampler,
            pipeline: None,
            cached: None,
        })
    }

    pub(super) fn reset(&mut self) {
        self.cached = None;
    }

    fn prepare_pipeline(&mut self, gpu: &WindowsGpuDevice, format: wgpu::TextureFormat) {
        if self
            .pipeline
            .as_ref()
            .is_some_and(|(cached, _)| *cached == format)
        {
            return;
        }
        let device = gpu.device();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("zorya-native-chrome-composition"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("zorya-native-chrome-composition"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        self.pipeline = Some((format, pipeline));
    }

    fn prepare_header(&mut self, gpu: &WindowsGpuDevice, frame: &ChromeFrame, origin: &str) {
        if self
            .cached
            .as_ref()
            .is_some_and(|(cached, page, _)| cached == frame && page == origin)
        {
            return;
        }
        let image = paint_header(frame, &self.font, origin);
        let extent = wgpu::Extent3d {
            width: frame.layout.width,
            height: frame.layout.header_height(),
            depth_or_array_layers: 1,
        };
        let texture = gpu.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("zorya-browser-owned-chrome"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        gpu.queue().write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &image.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(extent.width * 4),
                rows_per_image: Some(extent.height),
            },
            extent,
        );
        self.cached = Some((frame.clone(), origin.to_owned(), texture));
    }

    pub(super) fn present(
        &mut self,
        gpu: &WindowsGpuDevice,
        surface: &WindowsGpuSurface,
        web: &wgpu::Texture,
        frame: &ChromeFrame,
        origin: &str,
    ) -> Result<(), WindowsGpuError> {
        let format = surface.format().ok_or(WindowsGpuError::SuspendedSurface)?;
        self.prepare_pipeline(gpu, format);
        self.prepare_header(gpu, frame, origin);
        let output = surface.acquire()?;
        let target_view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let (_, pipeline) = self.pipeline.as_ref().expect("prepared chrome pipeline");
        let (_, _, header) = self.cached.as_ref().expect("prepared chrome texture");
        let layout = pipeline.get_bind_group_layout(0);
        let bind = |texture: &wgpu::Texture| {
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            gpu.device().create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("zorya-composition-source"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        };
        let header_bind = bind(header);
        let web_bind = bind(web);
        let mut encoder = gpu
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("zorya-chrome-and-web-frame"),
            });
        {
            let attachments = [Some(wgpu::RenderPassColorAttachment {
                view: &target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("zorya-isolated-chrome-and-web"),
                color_attachments: &attachments,
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            let width = frame.layout.width;
            let header_height = frame.layout.header_height();
            let web_height = frame.layout.content_height();
            // The untrusted Web texture cannot write into privileged chrome pixels.
            pass.set_viewport(
                0.0,
                header_height as f32,
                width as f32,
                web_height as f32,
                0.0,
                1.0,
            );
            pass.set_scissor_rect(0, header_height, width, web_height);
            pass.set_bind_group(0, &web_bind, &[]);
            pass.draw(0..3, 0..1);
            pass.set_viewport(0.0, 0.0, width as f32, header_height as f32, 0.0, 1.0);
            pass.set_scissor_rect(0, 0, width, header_height);
            pass.set_bind_group(0, &header_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue().submit([encoder.finish()]);
        gpu.queue().present(output);
        Ok(())
    }
}
