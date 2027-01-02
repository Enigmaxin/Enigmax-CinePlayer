#!/usr/bin/env bash
# Build the clear-disc reader in a fresh staging directory, never in the release tree.
set -euo pipefail
[[ "$MSYSTEM" == UCRT64 ]]
archive=$(realpath "$1")
echo "a0d47876548bec806774bbf8dbf20bb19ba139464383156b32eb8e59915b90a9  $archive" | sha256sum -c -
mkdir "$2"
cd "$2"
tar xf "$archive"
src=libdvdread-7.1.1
sed -i '/\/\* Actually dlopen \*\//,/\/\* Locate the functions, DVD_V or DVD_A \*\//c\  dvdcss_library = NULL;' "$src/src/dvd_input.c"
grep -q 'dvdcss_library = NULL;' "$src/src/dvd_input.c"
meson setup readbuild "$src" --buildtype=release -Dlibdvdcss=disabled -Ddlfcn=builtin
meson compile -C readbuild
cp readbuild/src/libdvdread-8.dll .
cp /ucrt64/bin/libdvdnav-4.dll .
if objdump -p libdvdread-8.dll | grep -i 'DLL Name:.*dvdcss'; then exit 1; fi
