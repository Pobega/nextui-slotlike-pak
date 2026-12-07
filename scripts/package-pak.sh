#!/bin/sh
# Package Slotlike.pak for one or more target platforms into dist/.
set -eu

if [ "$#" -lt 2 ]; then
    echo "Usage: $0 <pak_name> <platform1> [platform2 ...]" >&2
    exit 1
fi

pak_name="$1"
shift

app_name="slotlike"
shim_name="libslotlike_simple.so"
build_dir="build"
dist_dir="dist"
staging_dir="${build_dir}/staging"
zip_path="${PWD}/${dist_dir}/${pak_name}.pak.zip"

stage_base_files() {
    dest="$1"
    mkdir -p "$dest"
    cp pak.json launch.sh README.md LICENSE "$dest/"
    chmod 0755 "$dest/launch.sh"
    cp -r themes "$dest/themes"
}

stage_platform_bins() {
    platform="$1"
    dest="$2"
    mkdir -p "$dest"
    cp "${build_dir}/bin/${platform}/${app_name}" \
       "${build_dir}/bin/${platform}/${shim_name}" "$dest/"
    chmod 0755 "$dest/${app_name}" "$dest/${shim_name}"
}

for platform in "$@"; do
    bin_dir="${build_dir}/bin/${platform}"
    if [ ! -f "${bin_dir}/${app_name}" ] || [ ! -f "${bin_dir}/${shim_name}" ]; then
        echo "Error: missing built artifacts for '${platform}' in ${bin_dir}. Run 'make build-${platform}' first." >&2
        exit 1
    fi
done

rm -rf "$staging_dir" "$zip_path"
mkdir -p "${staging_dir}/bin" "$dist_dir"
stage_base_files "$staging_dir"

for platform in "$@"; do
    tool_dir="${dist_dir}/Tools/${platform}/${pak_name}.pak"
    rm -rf "$tool_dir"
    stage_base_files "$tool_dir"
    stage_platform_bins "$platform" "${staging_dir}/bin/${platform}"
    stage_platform_bins "$platform" "${tool_dir}/bin/${platform}"
done

if command -v zip >/dev/null 2>&1; then
    (cd "$staging_dir" && zip -rq "$zip_path" .)
else
    (cd "$staging_dir" && python3 -m zipfile -c "$zip_path" .)
fi

echo "Packaged ${dist_dir}/${pak_name}.pak.zip"
