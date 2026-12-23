// Pinned versions, all under the Apache License 2.0: Kotlin 2.5.0, Compose Multiplatform 1.13.0
// (its desktop runtime, Skiko and Material 3). The lockfile next to this file pins every
// library they bring. The host is a test tool: nothing of it is shipped.
plugins {
    kotlin("jvm") version "2.5.0"
    kotlin("plugin.compose") version "2.5.0"
    id("org.jetbrains.compose") version "1.13.0"
    application
}

dependencies {
    implementation(compose.desktop.currentOs)
    implementation("org.jetbrains.compose.material3:material3:1.13.0")
}

dependencyLocking {
    lockAllConfigurations()
}

kotlin {
    jvmToolchain(21)
}

application {
    mainClass.set("HostKt")
}
