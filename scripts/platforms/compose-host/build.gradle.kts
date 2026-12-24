// Pinned versions, all under the Apache License 2.0: Kotlin 2.5.0, Compose Multiplatform 1.13.0
// (its desktop runtime, Skiko and Material 3). The lockfile next to this file pins every
// library they bring. The host is a test tool: nothing of it is shipped.
plugins {
    kotlin("jvm") version "2.5.0"
    kotlin("plugin.compose") version "2.5.0"
    id("org.jetbrains.compose") version "1.13.0"
}

dependencies {
    // Skiko comes with its libraries for every machine, so the host and its lockfile name none.
    implementation(compose.desktop.common)
    implementation("org.jetbrains.compose.material3:material3:1.13.0")
}

dependencyLocking {
    lockAllConfigurations()
}

kotlin {
    jvmToolchain(21)
}

/** Compiles the host and writes the class path that starts it, so that a script can start it
 *  more than once: `java -cp "$(cat build/classpath.txt)" HostKt`. */
tasks.register("classpath") {
    val files: FileCollection = sourceSets.main.get().runtimeClasspath
    val output = layout.buildDirectory.file("classpath.txt")
    inputs.files(files)
    outputs.file(output)
    doLast { output.get().asFile.writeText(files.asPath) }
}
