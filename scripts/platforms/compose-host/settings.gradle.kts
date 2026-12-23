// The Compose reference host: draws Material 3 composables offscreen on the JVM with
// ImageComposeScene, headless and without an Android SDK. scripts/platforms/compose-controls.mjs
// copies this project into target/compose-host/project and runs it there, so no build output
// lands in the repository.
pluginManagement {
    repositories {
        gradlePluginPortal()
        mavenCentral()
        google()
    }
}

dependencyResolutionManagement {
    repositories {
        mavenCentral()
        google()
    }
}

rootProject.name = "dui-compose-host"
