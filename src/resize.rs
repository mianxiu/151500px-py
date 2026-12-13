//! Bridge-style resize planning, strictly forbidding enlargement across all modes.
#![allow(dead_code)]

use crate::settings::ExportSettings;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq)]
pub enum ResizeError {
    EnlargeRequired(String),
    Invalid(String),
}

impl std::fmt::Display for ResizeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResizeError::EnlargeRequired(msg) | ResizeError::Invalid(msg) => write!(f, "{msg}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResizePlan {
    pub width: i64,
    pub height: i64,
    pub resolution: f64,
    pub resample: i32,
    pub crop: Option<[f64; 4]>,
}

pub fn resample_code(name: &str) -> i32 {
    match name {
        "automatic" => 8,
        "bicubic" => 4,
        "bicubic_sharper" => 5,
        "bicubic_smoother" => 6,
        "bilinear" => 3,
        "nearest" => 2,
        _ => 5,
    }
}

pub fn ensure_no_enlargement(
    source_width: f64,
    source_height: f64,
    target_width: f64,
    target_height: f64,
) -> Result<(), ResizeError> {
    if target_width > source_width + 1e-7 || target_height > source_height + 1e-7 {
        return Err(ResizeError::EnlargeRequired(format!(
            "需要放大：可用尺寸 {:.0}×{:.0} px，目标 {:.0}×{:.0} px，已跳过。",
            source_width, source_height, target_width, target_height
        )));
    }
    Ok(())
}

pub fn resize_plan(
    mut width: f64,
    mut height: f64,
    original_resolution: f64,
    settings: &ExportSettings,
) -> Result<ResizePlan, ResizeError> {
    let settings = settings.clone().normalize();
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(ResizeError::Invalid("源图像尺寸无效。".to_string()));
    }
    if settings.resize_mode == "legacy" {
        return Err(ResizeError::Invalid("原有裁剪模式由原导出流程处理。".to_string()));
    }

    let mut crop = None;
    let factor;
    let resolution;

    if settings.resize_mode == "scale" {
        factor = settings.scale_percent / 100.0;
        resolution = original_resolution;
    } else {
        resolution = settings.resolution * if settings.resolution_unit == "ppcm" { 2.54 } else { 1.0 };
        let unit_factor = match settings.dimension_unit.as_str() {
            "pixels" => 1.0,
            "inches" => resolution,
            "cm" => resolution / 2.54,
            _ => 1.0,
        };
        let target_width = settings.dimension * unit_factor;
        let target_height = settings.height * unit_factor;

        if settings.resize_fit == "fill" {
            let ratio = target_width / target_height;
            let crop_width = width.min(height * ratio);
            let crop_height = height.min(width / ratio);
            let left = (width - crop_width) / 2.0;
            let top = (height - crop_height) / 2.0;
            crop = Some([left, top, left + crop_width, top + crop_height]);
            width = crop_width;
            height = crop_height;
            factor = target_width / width;
        } else if settings.resize_axis == "long_edge" {
            factor = target_width / width.max(height);
        } else if settings.resize_axis == "short_edge" {
            factor = target_width / width.min(height);
        } else {
            factor = (target_width / width).min(target_height / height);
        }
    }

    ensure_no_enlargement(width, height, width * factor, height * factor)?;
    let output_width = (width * factor).round().max(1.0) as i64;
    let output_height = (height * factor).round().max(1.0) as i64;
    if output_width.max(output_height) > 300_000 {
        return Err(ResizeError::Invalid(
            "输出尺寸超过 Photoshop 的 300000 像素范围，请减小尺寸或缩放比例。".to_string(),
        ));
    }

    Ok(ResizePlan {
        width: output_width,
        height: output_height,
        resolution,
        resample: resample_code(&settings.resample),
        crop,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resize_settings() -> ExportSettings {
        ExportSettings {
            resize_mode: "resize".to_string(),
            ..ExportSettings::default()
        }
    }

    #[test]
    fn percentage_preserves_resolution() {
        let mut s = ExportSettings::default();
        s.resize_mode = "scale".to_string();
        s.scale_percent = 50.0;
        let plan = resize_plan(4000.0, 2000.0, 72.0, &s).unwrap();
        assert_eq!((plan.width, plan.height, plan.resolution), (2000, 1000, 72.0));
        assert!(plan.crop.is_none());
    }

    #[test]
    fn fit_fill_and_no_enlargement() {
        let mut s = resize_settings();
        s.resize_fit = "fill".to_string();
        s.dimension = 1000.0;
        s.height = 1000.0;
        let plan = resize_plan(4000.0, 2000.0, 72.0, &s).unwrap();
        assert_eq!(plan.crop, Some([1000.0, 0.0, 3000.0, 2000.0]));
        assert_eq!((plan.width, plan.height), (1000, 1000));

        assert!(matches!(
            resize_plan(800.0, 400.0, 72.0, &s),
            Err(ResizeError::EnlargeRequired(_))
        ));
    }

    #[test]
    fn physical_units_and_limits() {
        let mut s = resize_settings();
        s.dimension = 10.0;
        s.dimension_unit = "cm".to_string();
        s.resolution = 100.0;
        s.resolution_unit = "ppcm".to_string();
        let plan = resize_plan(4000.0, 2000.0, 72.0, &s).unwrap();
        assert_eq!(plan.width, 1000);
        assert!((plan.resolution - 254.0).abs() < 1e-6);
    }
}
