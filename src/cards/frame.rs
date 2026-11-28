//! The refit frame is one surface so its rim and bindings share a single silhouette.
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("4dedc56b-8e12-4ac8-99cc-4890fa767be8");

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Frame {
    #[uniform(0)]
    pub rim: LinearRgba,
}

impl UiMaterial for Frame {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub struct FramePlugin;

impl Plugin for FramePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<Frame>::default());
        load_internal_asset!(app, SHADER, "frame.wesl", Shader::from_wesl);
    }
}
