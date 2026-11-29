plugins {
    id("com.android.application") version "9.1.1"
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.20"
}

android {
    namespace = "sh.dui.gridsource"
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }
    defaultConfig {
        applicationId = "sh.dui.gridsource"
        minSdk = 26
        targetSdk = 34
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    testOptions {
        unitTests.isIncludeAndroidResources = true
        unitTests.isReturnDefaultValues = true
    }
    lint { checkReleaseBuilds = false }
}

dependencies {
    // sdkDownload is disabled in gradle.properties. Do not accept an SDK license to fetch platform 37.
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation(platform("androidx.compose:compose-bom:2026.11.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.16.1")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}

val gridOut = System.getenv("GRID_SOURCE_OUT") ?: layout.buildDirectory.dir("grid-capture").get().asFile.absolutePath
tasks.withType<Test> {
    outputs.upToDateWhen { false }
    outputs.doNotCacheIf("Record a fresh pair of Canvas captures for each run") { true }
    maxHeapSize = "2g"
    systemProperty("gridsource.out", gridOut)
    systemProperty("gridsource.plan", "$gridOut/plan.json")
    testLogging {
        events("passed", "failed", "skipped")
        showStandardStreams = true
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}
