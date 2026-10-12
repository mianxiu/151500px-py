"""Bridge-style resize planning, separate from MAIN layer processing."""
import math
from Modules.exportSettings import normalize


RESAMPLE_METHODS = {"automatic": 8, "bicubic": 4, "bicubic_sharper": 5,
                    "bicubic_smoother": 6, "bilinear": 3, "nearest": 2}


class EnlargeRequired(ValueError):
    """The requested export requires enlargement and must not be saved."""


def ensure_no_enlargement(source_width, source_height, target_width, target_height):
    if target_width > source_width + 1e-7 or target_height > source_height + 1e-7:
        raise EnlargeRequired("需要放大：可用尺寸 {:.0f}×{:.0f} px，目标 {:.0f}×{:.0f} px，已跳过。".format(
            source_width, source_height, target_width, target_height))


def resize_plan(width, height, original_resolution, settings):
    settings = normalize(settings)
    width, height = float(width), float(height)
    if not all(math.isfinite(value) and value > 0 for value in (width, height)):
        raise ValueError("源图像尺寸无效。")
    mode = settings["resize_mode"]
    if mode == "legacy":
        raise ValueError("原有裁剪模式由原导出流程处理。")
    crop = None
    if mode == "scale":
        factor = settings["scale_percent"] / 100
        resolution = float(original_resolution)
    else:
        resolution = settings["resolution"] * (2.54 if settings["resolution_unit"] == "ppcm" else 1)
        unit_factor = {"pixels": 1, "inches": resolution, "cm": resolution / 2.54}[settings["dimension_unit"]]
        target_width = settings["dimension"] * unit_factor
        target_height = settings["height"] * unit_factor
        if settings["resize_fit"] == "fill":
            # Center-crop to the target aspect ratio before a single resample.
            ratio = target_width / target_height
            crop_width, crop_height = min(width, height * ratio), min(height, width / ratio)
            left, top = (width - crop_width) / 2, (height - crop_height) / 2
            crop = [left, top, left + crop_width, top + crop_height]
            width, height = crop_width, crop_height
            factor = target_width / width
        elif settings["resize_axis"] == "long_edge":
            factor = target_width / max(width, height)
        elif settings["resize_axis"] == "short_edge":
            factor = target_width / min(width, height)
        else:
            factor = min(target_width / width, target_height / height)
    ensure_no_enlargement(width, height, width * factor, height * factor)
    output_width, output_height = max(1, round(width * factor)), max(1, round(height * factor))
    if max(output_width, output_height) > 300000:
        raise ValueError("输出尺寸超过 Photoshop 的 300000 像素范围，请减小尺寸或缩放比例。")
    return {"width": output_width, "height": output_height, "resolution": resolution,
            "resample": RESAMPLE_METHODS[settings["resample"]], "crop": crop}


def apply_resize(document, settings):
    plan = resize_plan(document.width, document.height, document.resolution, settings)
    if plan["crop"]:
        document.crop(bounds=plan["crop"])
    document.resizeImage(plan["width"], plan["height"], plan["resolution"], plan["resample"])
    return plan
