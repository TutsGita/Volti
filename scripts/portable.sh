#!/usr/bin/env sh
# Builds the portable ZIP on Linux or macOS with Mono's C# compiler and MinGW's windres.
# The Windows build (scripts/build.ps1 and scripts/package.ps1) remains the reference build.
# Usage: sh scripts/portable.sh [output-folder]
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/.*AssemblyInformationalVersion("\([^"]*\)").*/\1/p' "$root/src/Shared/AppInfo.cs")
dist=${1:-"$root/dist/release/$version"}
work="$root/build/portable"
app="$work/Volti"
windres=${WINDRES:-x86_64-w64-mingw32-windres}
rm -rf "$work" && mkdir -p "$app" "$dist"

# Win32 resources: icon, application manifest (DPI awareness) and version information.
commas=$(echo "$version" | tr '.' ',')
cat > "$work/Volti.rc" <<RC
1 ICON "$root/assets/Volti.ico"
1 24 "$root/src/Volti.manifest"
1 VERSIONINFO
FILEVERSION $commas,0
PRODUCTVERSION $commas,0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Volti"
      VALUE "FileVersion", "$version.0"
      VALUE "ProductName", "Volti"
      VALUE "ProductVersion", "$version"
      VALUE "LegalCopyright", "AGPL-3.0-only"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
RC
"$windres" -O res -i "$work/Volti.rc" -o "$work/Volti.res"

refs="-r:System.Windows.Forms.dll -r:System.Drawing.dll -r:System.Web.Extensions.dll -r:System.Core.dll"
flags="-nologo -langversion:5 -warnaserror+ -optimize+ -platform:anycpu -target:winexe -win32res:$work/Volti.res"
mcs $flags -out:"$app/Volti.exe" $refs "$root"/src/Shared/*.cs "$root"/src/Monitor/*.cs
mcs $flags -out:"$app/Volti.UI.exe" $refs "$root"/src/Shared/*.cs "$root"/src/Panel/*.cs

cp -r "$root/assets" "$app/"
mkdir -p "$app/docs"
cp "$root/docs/banner.png" "$root/docs/preview-panel.png" "$root/docs/release-$version.md" "$app/docs/"
cp "$root/LICENSE" "$root/THIRD_PARTY_NOTICES.md" "$root/README.md" "$root/CHANGELOG.md" "$app/"

zip="$dist/Volti-$version-portable.zip"
rm -f "$zip"
(cd "$app" && zip -qr -X "$zip" .)
(cd "$dist" && sha256sum "Volti-$version-portable.zip" > "Volti-$version-portable.zip.sha256")
echo "Portable package: $zip"
