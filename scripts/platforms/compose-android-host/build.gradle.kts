// Compiles the Compose cases of the Android host. The libraries come unpacked and checked from
// scripts/platforms/android-host/libraries.mjs: `-Plibraries` is the class path of layoutlib, of
// Jetpack Compose and of the host's own classes, and `-Pclasses` the folder to write.
plugins {
    kotlin("jvm") version "2.5.0"
    kotlin("plugin.compose") version "2.5.0"
}

dependencies {
    compileOnly(files(providers.gradleProperty("libraries").get().split(":").filter { it.isNotEmpty() }))
}

dependencyLocking {
    lockAllConfigurations()
}

kotlin {
    jvmToolchain(21)
}

tasks.register<Sync>("write") {
    from(sourceSets.main.get().output)
    into(providers.gradleProperty("classes"))
}
