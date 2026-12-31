FROM gcr.io/oss-fuzz-base/base-builder-rust:latest@sha256:923f529e6aacda622ac6470456b9ba97448209ab7cb7f38b96a338851eee7acf

COPY . $SRC/lterminal
# ClusterFuzzLite ejecuta $SRC/build.sh: sin esta copia, la compilación fallaba siempre.
COPY .clusterfuzzlite/build.sh $SRC/build.sh
WORKDIR $SRC/lterminal
