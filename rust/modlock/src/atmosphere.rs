//! atmosphere provides model appearance and map atmosphere helpers: tinting
//! and fading models, switching compiled material groups, and tuning the map's
//! sun light, sky brightness, volumetric fog controller, and gradient fog.

use crate::generated::{
    find_entities, fire_input, write_field, EntityValue, FieldType, FieldValue,
};

/// pack_color encodes 0..255 RGBA channels into Modlock's `0xRRGGBBAA` integer.
pub fn pack_color(r: f64, g: f64, b: f64, a: f64) -> u32 {
    let channel = |v: f64| v.round().clamp(0.0, 255.0) as u32;
    (channel(r) << 24) | (channel(g) << 16) | (channel(b) << 8) | channel(a)
}

/// set_render_color tints a model entity with 0..255 RGB channels and
/// optionally updates its translucency alpha (0..255).
pub fn set_render_color(handle: u32, r: f64, g: f64, b: f64, alpha: Option<f64>) -> bool {
    let value = EntityValue::Color(pack_color(r, g, b, 255.0));
    let ok = fire_input(handle, "Color", Some(&value), None);
    match alpha {
        Some(a) => set_render_alpha(handle, a) && ok,
        None => ok,
    }
}

/// set_render_alpha sets a model entity's render opacity from 0 to 255.
pub fn set_render_alpha(handle: u32, alpha: f64) -> bool {
    let clamped = alpha.round().clamp(0.0, 255.0) as i32;
    let value = EntityValue::Integer(clamped);
    fire_input(handle, "Alpha", Some(&value), None)
}

/// MaterialGroup selects a compiled model's material group by name or skin
/// index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaterialGroup {
    /// Named switches to a named group via `SetMaterialGroup`.
    Named(String),
    /// Index switches to a numeric skin index via `Skin`.
    Index(i32),
}

impl From<&str> for MaterialGroup {
    fn from(name: &str) -> Self {
        MaterialGroup::Named(name.to_owned())
    }
}

impl From<String> for MaterialGroup {
    fn from(name: String) -> Self {
        MaterialGroup::Named(name)
    }
}

impl From<i32> for MaterialGroup {
    fn from(index: i32) -> Self {
        MaterialGroup::Index(index)
    }
}

/// set_material_group switches a compiled model's material group by name or
/// skin index, letting one model swap lighting or diagnostic material sets in
/// place.
pub fn set_material_group(handle: u32, group: impl Into<MaterialGroup>) -> bool {
    match group.into() {
        MaterialGroup::Index(index) => {
            let value = EntityValue::Integer(index);
            fire_input(handle, "Skin", Some(&value), None)
        }
        MaterialGroup::Named(name) => {
            let value = EntityValue::Text(name);
            fire_input(handle, "SetMaterialGroup", Some(&value), None)
        }
    }
}

/// AtmosphereOptions tunes the map's sky, sun light, and fog entities.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AtmosphereOptions {
    /// sun_color tints `light_environment` as 0..255 RGB.
    pub sun_color: Option<[f64; 3]>,
    /// sun_brightness sets `light_environment`'s direct light brightness.
    pub sun_brightness: Option<f32>,
    /// sky_intensity sets `light_environment`'s ambient sky light intensity.
    pub sky_intensity: Option<f32>,
    /// sky_brightness scales `env_sky` brightness.
    pub sky_brightness: Option<f32>,
    /// volumetric_scattering sets `env_volumetric_fog_controller` scattering.
    pub volumetric_scattering: Option<f32>,
    /// volumetric_anisotropy sets `env_volumetric_fog_controller` anisotropy (-1..1).
    pub volumetric_anisotropy: Option<f32>,
    /// volumetric_draw_distance sets `env_volumetric_fog_controller` draw distance.
    pub volumetric_draw_distance: Option<f32>,
    /// gradient_fog_color tints `env_gradient_fog` as 0..255 RGB.
    pub gradient_fog_color: Option<[f64; 3]>,
    /// gradient_fog_start sets `env_gradient_fog` start distance in world units.
    pub gradient_fog_start: Option<f32>,
    /// gradient_fog_end sets `env_gradient_fog` end distance in world units.
    pub gradient_fog_end: Option<f32>,
    /// gradient_fog_max_opacity sets `env_gradient_fog` max opacity (0..1).
    pub gradient_fog_max_opacity: Option<f32>,
}

/// set_atmosphere applies any provided sky, sun, volumetric fog, and gradient
/// fog settings to the active world's matching atmosphere entities. Missing
/// entities are skipped so the call works on any map.
pub fn set_atmosphere(options: &AtmosphereOptions) {
    set_light(options);
    set_sky(options);
    set_volumetric_fog(options);
    set_gradient_fog(options);
}

/// set_light sets the sun's tint and brightness and the ambient sky light.
fn set_light(options: &AtmosphereOptions) {
    if options.sun_color.is_none()
        && options.sun_brightness.is_none()
        && options.sky_intensity.is_none()
    {
        return;
    }
    for light in find_entities("light_environment") {
        set_color(light, "SetColor", options.sun_color);
        set_float(
            light,
            "CBarnLight",
            "m_flBrightness",
            options.sun_brightness,
        );
        set_float(
            light,
            "CEnvironmentLight",
            "m_flSkyIntensity",
            options.sky_intensity,
        );
    }
}

/// set_sky scales the skybox's exposure.
fn set_sky(options: &AtmosphereOptions) {
    if options.sky_brightness.is_none() {
        return;
    }
    for sky in find_entities("env_sky") {
        set_float(
            sky,
            "CEnvSky",
            "m_flBrightnessScale",
            options.sky_brightness,
        );
    }
}

/// set_volumetric_fog sets the volumetric fog's scattering, anisotropy and reach.
fn set_volumetric_fog(options: &AtmosphereOptions) {
    if options.volumetric_scattering.is_none()
        && options.volumetric_anisotropy.is_none()
        && options.volumetric_draw_distance.is_none()
    {
        return;
    }
    let owner = "CEnvVolumetricFogController";
    for fog in find_entities("env_volumetric_fog_controller") {
        set_float(fog, owner, "m_flScattering", options.volumetric_scattering);
        set_float(fog, owner, "m_flAnisotropy", options.volumetric_anisotropy);
        set_float(
            fog,
            owner,
            "m_flDrawDistance",
            options.volumetric_draw_distance,
        );
    }
}

/// set_gradient_fog sets the horizon haze's color, distances and opacity.
fn set_gradient_fog(options: &AtmosphereOptions) {
    if options.gradient_fog_color.is_none()
        && options.gradient_fog_start.is_none()
        && options.gradient_fog_end.is_none()
        && options.gradient_fog_max_opacity.is_none()
    {
        return;
    }
    for fog in find_entities("env_gradient_fog") {
        set_color(fog, "SetFogColor", options.gradient_fog_color);
        set_float(
            fog,
            "CGradientFog",
            "m_flFogStartDistance",
            options.gradient_fog_start,
        );
        set_float(
            fog,
            "CGradientFog",
            "m_flFogEndDistance",
            options.gradient_fog_end,
        );
        set_float(
            fog,
            "CGradientFog",
            "m_flFogMaxOpacity",
            options.gradient_fog_max_opacity,
        );
    }
}

/// set_color sends an entity's color input rgb, when given.
fn set_color(handle: u32, input: &str, rgb: Option<[f64; 3]>) {
    if let Some([r, g, b]) = rgb {
        let value = EntityValue::Color(pack_color(r, g, b, 255.0));
        fire_input(handle, input, Some(&value), None);
    }
}

/// set_float writes value to a float32 field declared on owner, when given.
fn set_float(handle: u32, owner: &str, field: &str, value: Option<f32>) {
    if let Some(v) = value {
        let val = FieldValue::Number(v as f64);
        write_field(handle, owner, field, FieldType::Float32, &val);
    }
}
