#!/bin/sh
# The Java corpus of the Glove Code (code-04, task 1.1): downloads (a shallow clone, into a cache
# folder) the spring-petclinic and the gs-rest-service, then runs the test that imports each
# project with jdtls and counts the classpath errors, with the projects of
# crates/code/tests/java/ (Eclipse with lib/*.jar, IntelliJ only, Lombok, the class to generate).
#
#   tools/java-corpus.sh            download (once) and measure
#   tools/java-corpus.sh --only-get download only
#
# It needs git, a JDK and the jdtls installed by the Glove Code (the status bar of a .java file).
# GLOVE_JAVA_CORPUS chooses the folder (default ~/.cache/glove/java-corpus).
set -e
DIR=${GLOVE_JAVA_CORPUS:-$HOME/.cache/glove/java-corpus}
mkdir -p "$DIR"
get() {
    if [ ! -d "$DIR/$1/.git" ]; then
        git clone -q --depth 1 "$2" "$DIR/$1"
    fi
}
get spring-petclinic https://github.com/spring-projects/spring-petclinic.git
get gs-rest-service https://github.com/spring-guides/gs-rest-service.git
[ "$1" = "--only-get" ] && exit 0
cd "$(dirname "$0")/.."
GLOVE_JAVA_CORPUS="$DIR" exec cargo test -q --release -p glove-code --test java_corpus -- --ignored --nocapture
