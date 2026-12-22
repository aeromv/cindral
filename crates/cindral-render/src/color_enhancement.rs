// SPDX-License-Identifier: MIT OR Apache-2.0

//! One shared uniform for the world compositors. The HUD never samples it.

use wgpu::util::DeviceExt;

/// Color adjustments applied to the game scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorEnhancementSettings {
    /// Color strength, from grayscale at zero to the original colors at one.
    pub saturation: f32,
    /// Contrast around middle gray. One is neutral.
    pub contrast: f32,
    /// Brightness multiplier. One is neutral.
    pub brightness: f32,
    /// Extra saturation for muted colors. Zero is neutral.
    pub vibrance: f32,
}

pub(crate) struct ColorEnhancement {
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) group: wgpu::BindGroup,
    buffer: wgpu::Buffer,
    grade: [f32; 4],
}

impl ColorEnhancement {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let grade = [0.0; 4];
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("color enhancement settings"),
            contents: bytemuck::cast_slice(&grade),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("color enhancement layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(16),
                },
                count: None,
            }],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("color enhancement bind group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Self {
            layout,
            group,
            buffer,
            grade,
        }
    }

    pub(crate) fn set(
        &mut self,
        queue: &crate::frame_writes::FrameWrites,
        settings: Option<ColorEnhancementSettings>,
    ) {
        let grade = settings.map_or([0.0; 4], |settings| {
            let clamp = |value: f32, min, max, neutral| {
                if value.is_finite() {
                    value.clamp(min, max)
                } else {
                    neutral
                }
            };
            [
                clamp(settings.saturation, 0.0, 1.5, 1.0) - 1.0,
                clamp(settings.contrast, 0.75, 1.25, 1.0) - 1.0,
                clamp(settings.brightness, 0.75, 1.25, 1.0) - 1.0,
                clamp(settings.vibrance, 0.0, 0.5, 0.0),
            ]
        });
        if grade != self.grade {
            self.grade = grade;
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&grade));
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.grade != [0.0; 4]
    }
}

macro_rules! world_composite_shader {
    ($path:literal) => {
        concat!(include_str!("color_enhancement.wgsl"), include_str!($path))
    };
}

pub(crate) use world_composite_shader;
