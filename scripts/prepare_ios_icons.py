#!/usr/bin/env python3
import json
import plistlib
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


def main() -> None:
    if len(sys.argv) != 4:
        raise SystemExit(
            "Usage: prepare_ios_icons.py APP_BUNDLE ICON_PNG iphoneos|iphonesimulator"
        )

    app = Path(sys.argv[1]).resolve()
    source_icon = Path(sys.argv[2]).resolve()
    platform = sys.argv[3]
    if platform not in {"iphoneos", "iphonesimulator"}:
        raise SystemExit(f"Unsupported Apple platform: {platform}")
    if not app.is_dir() or not source_icon.is_file():
        raise SystemExit("The app bundle and source icon must exist.")
    if not shutil.which("sips"):
        raise SystemExit("sips is required to generate iOS icon sizes.")
    try:
        subprocess.run(
            ["xcrun", "--find", "actool"],
            check=True,
            capture_output=True,
            text=True,
        )
    except (FileNotFoundError, subprocess.CalledProcessError) as error:
        raise SystemExit(
            "Full Xcode is required for iOS icons. Install Xcode and select it with "
            "`xcode-select --switch /Applications/Xcode.app/Contents/Developer`."
        ) from error

    specs = [
        ("iphone", "20x20", "2x", 40, "AppIcon-iphone-20@2x.png"),
        ("iphone", "20x20", "3x", 60, "AppIcon-iphone-20@3x.png"),
        ("iphone", "29x29", "2x", 58, "AppIcon-iphone-29@2x.png"),
        ("iphone", "29x29", "3x", 87, "AppIcon-iphone-29@3x.png"),
        ("iphone", "40x40", "2x", 80, "AppIcon-iphone-40@2x.png"),
        ("iphone", "40x40", "3x", 120, "AppIcon-iphone-40@3x.png"),
        ("iphone", "60x60", "2x", 120, "AppIcon-iphone-60@2x.png"),
        ("iphone", "60x60", "3x", 180, "AppIcon-iphone-60@3x.png"),
        ("ipad", "20x20", "1x", 20, "AppIcon-ipad-20@1x.png"),
        ("ipad", "20x20", "2x", 40, "AppIcon-ipad-20@2x.png"),
        ("ipad", "29x29", "1x", 29, "AppIcon-ipad-29@1x.png"),
        ("ipad", "29x29", "2x", 58, "AppIcon-ipad-29@2x.png"),
        ("ipad", "40x40", "1x", 40, "AppIcon-ipad-40@1x.png"),
        ("ipad", "40x40", "2x", 80, "AppIcon-ipad-40@2x.png"),
        ("ipad", "76x76", "1x", 76, "AppIcon-ipad-76@1x.png"),
        ("ipad", "76x76", "2x", 152, "AppIcon-ipad-76@2x.png"),
        ("ipad", "83.5x83.5", "2x", 167, "AppIcon-ipad-83.5@2x.png"),
        ("ios-marketing", "1024x1024", "1x", 1024, "AppIcon-marketing.png"),
    ]

    info_plist = app / "Info.plist"
    with info_plist.open("rb") as file:
        plist = plistlib.load(file)

    with tempfile.TemporaryDirectory() as temp_dir:
        temp_path = Path(temp_dir)
        catalog = temp_path / "Assets.xcassets" / "AppIcon.appiconset"
        catalog.mkdir(parents=True)
        images = []
        for idiom, size, scale, pixels, filename in specs:
            output = catalog / filename
            subprocess.run(
                [
                    "sips",
                    "-s",
                    "format",
                    "png",
                    "-z",
                    str(pixels),
                    str(pixels),
                    str(source_icon),
                    "--out",
                    str(output),
                ],
                check=True,
                stdout=subprocess.DEVNULL,
            )
            images.append(
                {
                    "filename": filename,
                    "idiom": idiom,
                    "scale": scale,
                    "size": size,
                }
            )

        (catalog / "Contents.json").write_text(
            json.dumps(
                {"images": images, "info": {"author": "xcode", "version": 1}},
                indent=2,
            )
            + "\n",
            encoding="utf-8",
        )

        partial_plist = temp_path / "partial-info.plist"
        subprocess.run(
            [
                "xcrun",
                "actool",
                "--platform",
                platform,
                "--minimum-deployment-target",
                "13.0",
                "--target-device",
                "iphone",
                "--target-device",
                "ipad",
                "--app-icon",
                "AppIcon",
                "--compile",
                str(app),
                "--output-partial-info-plist",
                str(partial_plist),
                str(temp_path / "Assets.xcassets"),
            ],
            check=True,
        )
        with partial_plist.open("rb") as file:
            generated_plist = plistlib.load(file)

    for key in ("CFBundleIcons", "CFBundleIcons~ipad", "CFBundleIconName"):
        if key in generated_plist:
            plist[key] = generated_plist[key]

    with info_plist.open("wb") as file:
        plistlib.dump(plist, file, fmt=plistlib.FMT_XML, sort_keys=False)


if __name__ == "__main__":
    main()
