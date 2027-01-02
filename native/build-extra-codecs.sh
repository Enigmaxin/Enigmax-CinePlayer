#!/usr/bin/env bash
# MSYS2 UCRT64. First install signed libcdio-paranoia, codec2 and xevd packages.
set -euo pipefail
[[ "$MSYSTEM" == UCRT64 ]]
src=$(realpath "${1:?parent directory of the three codec repositories}")
build=$(realpath -m "${2:?engine build directory}")
prefix="$build/prefix"
check() {
    if [[ ! -d "$src/$1/.git" ]]; then
        [[ "$(cat "$src/$1/.source-revision")" == "$2" ]] || exit 1
        return
    fi
    [[ "$(git -C "$src/$1" rev-parse HEAD)" == "$2" ]]
    git -C "$src/$1" -c core.autocrlf=true diff --quiet HEAD -- || {
        printf 'Modified source: %s\n' "$1" >&2
        exit 1
    }
}
check davs2 b41cf117452e2d73d827f02d3e30aa20f1c721ac
check uavs3d 0e20d2c291853f196c68922a264bcd8471d75b68
check SVT-JPEG-XS 0ac6742972e095c71a27a3ba382ab86f10e0c00a
for name in uavs3d SVT-JPEG-XS; do
    (cd "$src/$name"
     cmake -B "$build/b-$name" -G Ninja -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
        -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF \
        -DJPEGXS_LTO=OFF -DCOMPILE_10BIT=ON -DCMAKE_C_FLAGS="-std=gnu17"
     cmake --build "$build/b-$name" -j4
     cmake --install "$build/b-$name")
done
(cd "$src/davs2/build/linux"
 ./configure --prefix="$prefix" --enable-static --disable-cli --extra-cflags="-std=gnu++14"
 make -j4
 make install)
sed -i -e "s|^prefix=.*|prefix=$(cygpath -m "$prefix")|" -e 's/-ldavs2 *$/-ldavs2 -lstdc++ -lpthread/' "$prefix/lib/pkgconfig/davs2.pc"
