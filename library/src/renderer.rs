use std::mem::{offset_of, size_of};

use glam::{Mat4, Vec2, Vec3};
use glow::HasContext;

use crate::geometry::{Vertex, quad};

const MINIMUM_LINES: u32 = 240;
const ATTRIBUTES: [(&str, i32, usize); 4] = [
    ("a_position", 3, offset_of!(Vertex, position)),
    ("a_normal", 3, offset_of!(Vertex, normal)),
    ("a_uv", 2, offset_of!(Vertex, uv)),
    ("a_colour", 3, offset_of!(Vertex, colour)),
];

pub struct Renderer {
    gl: glow::Context,
    scene: SceneProgram,
    present_program: glow::Program,
    screen_quad: Mesh,
    stream_buffer: glow::Buffer,
    window_size: (u32, u32),
    target: Option<LowResolutionTarget>,
}

pub struct Mesh {
    buffer: glow::Buffer,
    vertex_count: i32,
}

pub struct Texture(glow::Texture);

#[derive(Clone, Copy)]
pub enum Shading {
    Lit { fog: Vec3, visibility: f32 },
    Flat,
}

impl Renderer {
    pub fn new(gl: glow::Context, embedded: bool) -> Result<Self, String> {
        let scene = SceneProgram::new(&gl, embedded)?;
        let present_program = link_program(
            &gl,
            embedded,
            include_str!("shaders/present.vert"),
            include_str!("shaders/present.frag"),
        )?;
        let screen_quad = upload_mesh(&gl, &screen_filling_quad())?;
        let stream_buffer = unsafe { gl.create_buffer()? };
        Ok(Self {
            gl,
            scene,
            present_program,
            screen_quad,
            stream_buffer,
            window_size: (0, 0),
            target: None,
        })
    }

    pub fn begin_frame(&mut self, window_size: (u32, u32)) -> Result<(), String> {
        if self.window_size != window_size || self.target.is_none() {
            if let Some(old) = self.target.take() {
                old.delete(&self.gl);
            }
            self.target = Some(LowResolutionTarget::new(&self.gl, window_size)?);
            self.window_size = window_size;
        }
        let target = self.target();
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer));
            self.gl
                .viewport(0, 0, target.width as i32, target.height as i32);
            self.gl.enable(glow::DEPTH_TEST);
            self.gl.depth_func(glow::LEQUAL);
            self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
            self.gl
                .clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        Ok(())
    }

    pub fn present(&self) {
        let target = self.target();
        let (width, height) = (
            (target.width * target.scale) as i32,
            (target.height * target.scale) as i32,
        );
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl
                .viewport(0, self.window_size.1 as i32 - height, width, height);
            self.gl.disable(glow::DEPTH_TEST);
            self.gl.use_program(Some(self.present_program));
            self.gl
                .bind_texture(glow::TEXTURE_2D, Some(target.colour.0));
        }
        self.draw_buffer(self.screen_quad.buffer, self.screen_quad.vertex_count);
    }

    pub fn draw(
        &self,
        mesh: &Mesh,
        texture: &Texture,
        camera: Mat4,
        model: Mat4,
        shading: Shading,
    ) {
        self.scene
            .activate(&self.gl, self.resolution(), camera, model, shading);
        unsafe { self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.0)) };
        self.draw_buffer(mesh.buffer, mesh.vertex_count);
    }

    pub fn draw_once(
        &self,
        vertices: &[Vertex],
        texture: &Texture,
        camera: Mat4,
        shading: Shading,
    ) {
        fill_buffer(&self.gl, self.stream_buffer, vertices, glow::STREAM_DRAW);
        let mesh = Mesh {
            buffer: self.stream_buffer,
            vertex_count: vertices.len() as i32,
        };
        self.draw(&mesh, texture, camera, Mat4::IDENTITY, shading);
    }

    pub fn clear_depth(&self) {
        unsafe { self.gl.clear(glow::DEPTH_BUFFER_BIT) };
    }

    pub fn resolution(&self) -> (u32, u32) {
        let target = self.target();
        (target.width, target.height)
    }

    pub fn aspect_ratio(&self) -> f32 {
        let (width, height) = self.resolution();
        width as f32 / height as f32
    }

    pub fn create_mesh(&self, vertices: &[Vertex]) -> Result<Mesh, String> {
        upload_mesh(&self.gl, vertices)
    }

    pub fn create_texture(&self, width: u32, height: u32, rgba: &[u8]) -> Result<Texture, String> {
        upload_texture(&self.gl, width, height, Some(rgba))
    }

    pub fn delete_texture(&self, texture: Texture) {
        unsafe { self.gl.delete_texture(texture.0) };
    }

    fn target(&self) -> &LowResolutionTarget {
        self.target
            .as_ref()
            .expect("begin_frame creates the target")
    }

    fn draw_buffer(&self, buffer: glow::Buffer, vertex_count: i32) {
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for (location, (_, components, offset)) in ATTRIBUTES.iter().enumerate() {
                self.gl.enable_vertex_attrib_array(location as u32);
                self.gl.vertex_attrib_pointer_f32(
                    location as u32,
                    *components,
                    glow::FLOAT,
                    false,
                    size_of::<Vertex>() as i32,
                    *offset as i32,
                );
            }
            self.gl.draw_arrays(glow::TRIANGLES, 0, vertex_count);
        }
    }
}

struct SceneProgram {
    program: glow::Program,
    camera: Option<glow::UniformLocation>,
    model: Option<glow::UniformLocation>,
    resolution: Option<glow::UniformLocation>,
    lit: Option<glow::UniformLocation>,
    fog_colour: Option<glow::UniformLocation>,
    visibility: Option<glow::UniformLocation>,
}

impl SceneProgram {
    fn new(gl: &glow::Context, embedded: bool) -> Result<Self, String> {
        let program = link_program(
            gl,
            embedded,
            include_str!("shaders/scene.vert"),
            include_str!("shaders/scene.frag"),
        )?;
        let uniform = |name| unsafe { gl.get_uniform_location(program, name) };
        Ok(Self {
            camera: uniform("u_camera"),
            model: uniform("u_model"),
            resolution: uniform("u_resolution"),
            lit: uniform("u_lit"),
            fog_colour: uniform("u_fog_colour"),
            visibility: uniform("u_visibility"),
            program,
        })
    }

    fn activate(
        &self,
        gl: &glow::Context,
        (width, height): (u32, u32),
        camera: Mat4,
        model: Mat4,
        shading: Shading,
    ) {
        let (lit, fog, visibility) = match shading {
            Shading::Lit { fog, visibility } => (1.0, fog, visibility),
            Shading::Flat => (0.0, Vec3::ZERO, 1.0),
        };
        unsafe {
            gl.use_program(Some(self.program));
            gl.uniform_matrix_4_f32_slice(self.camera.as_ref(), false, camera.as_ref());
            gl.uniform_matrix_4_f32_slice(self.model.as_ref(), false, model.as_ref());
            gl.uniform_2_f32(self.resolution.as_ref(), width as f32, height as f32);
            gl.uniform_1_f32(self.lit.as_ref(), lit);
            gl.uniform_1_f32(self.visibility.as_ref(), visibility);
            gl.uniform_3_f32(self.fog_colour.as_ref(), fog.x, fog.y, fog.z);
        }
    }
}

struct LowResolutionTarget {
    framebuffer: glow::Framebuffer,
    depth: glow::Renderbuffer,
    colour: Texture,
    width: u32,
    height: u32,
    scale: u32,
}

impl LowResolutionTarget {
    fn new(gl: &glow::Context, window_size: (u32, u32)) -> Result<Self, String> {
        let scale = whole_pixel_scale(window_size.1);
        let width = window_size.0.div_ceil(scale).max(1);
        let height = window_size.1.div_ceil(scale).max(1);
        let colour = upload_texture(gl, width, height, None)?;
        unsafe {
            let depth = gl.create_renderbuffer()?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
            gl.renderbuffer_storage(
                glow::RENDERBUFFER,
                glow::DEPTH_COMPONENT16,
                width as i32,
                height as i32,
            );

            let framebuffer = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(colour.0),
                0,
            );
            gl.framebuffer_renderbuffer(
                glow::FRAMEBUFFER,
                glow::DEPTH_ATTACHMENT,
                glow::RENDERBUFFER,
                Some(depth),
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("Incomplete framebuffer: {status:#x}"));
            }
            Ok(Self {
                framebuffer,
                depth,
                colour,
                width,
                height,
                scale,
            })
        }
    }

    fn delete(self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_renderbuffer(self.depth);
            gl.delete_texture(self.colour.0);
        }
    }
}

fn whole_pixel_scale(window_height: u32) -> u32 {
    (window_height / MINIMUM_LINES).max(1)
}

fn screen_filling_quad() -> [Vertex; 6] {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    quad(
        corners.map(|(x, y)| Vec3::new(x, y, 0.0)),
        Vec3::Z,
        [Vec2::ZERO; 4],
        [Vec3::ONE; 4],
    )
}

fn upload_mesh(gl: &glow::Context, vertices: &[Vertex]) -> Result<Mesh, String> {
    let buffer = unsafe { gl.create_buffer()? };
    fill_buffer(gl, buffer, vertices, glow::STATIC_DRAW);
    Ok(Mesh {
        buffer,
        vertex_count: vertices.len() as i32,
    })
}

fn fill_buffer(gl: &glow::Context, buffer: glow::Buffer, vertices: &[Vertex], usage: u32) {
    unsafe {
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(vertices), usage);
    }
}

fn upload_texture(
    gl: &glow::Context,
    width: u32,
    height: u32,
    rgba: Option<&[u8]>,
) -> Result<Texture, String> {
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        for (parameter, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
            (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, value as i32);
        }
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA as i32,
            width as i32,
            height as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(rgba),
        );
        Ok(Texture(texture))
    }
}

fn link_program(
    gl: &glow::Context,
    embedded: bool,
    vertex_source: &str,
    fragment_source: &str,
) -> Result<glow::Program, String> {
    let preamble = if embedded {
        "#version 100\nprecision highp float;\n"
    } else {
        "#version 120\n"
    };
    unsafe {
        let program = gl.create_program()?;
        for (stage, source) in [
            (glow::VERTEX_SHADER, vertex_source),
            (glow::FRAGMENT_SHADER, fragment_source),
        ] {
            let shader = gl.create_shader(stage)?;
            gl.shader_source(shader, &format!("{preamble}{source}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
        }
        for (location, (name, _, _)) in ATTRIBUTES.iter().enumerate() {
            gl.bind_attrib_location(program, location as u32, name);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_by_whole_pixels() {
        assert_eq!(whole_pixel_scale(1080), 4);
        assert_eq!(whole_pixel_scale(720), 3);
        assert_eq!(whole_pixel_scale(100), 1);
    }
}
