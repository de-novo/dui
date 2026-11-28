plugins {
    id("com.android.application") version "8.7.3"
    id("org.jetbrains.kotlin.android") version "2.0.21"
    id("org.jetbrains.kotlin.plugin.compose") version "2.0.21"
}

// Same pins as android-field-replay. sdkDownload is off so this project does not
// fetch platforms or write license files.
android {
    namespace = "sh.dui.fieldreplay"
    compileSdk = 34
    defaultConfig {
        applicationId = "sh.dui.fieldindependent"
        minSdk = 26
        targetSdk = 34
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    buildFeatures { compose = true }
    testOptions {
        unitTests.isIncludeAndroidResources = true
        unitTests.isReturnDefaultValues = true
    }
    lint { checkReleaseBuilds = false }
}

dependencies {
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation(platform("androidx.compose:compose-bom:2024.10.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.16.1")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}

val replayOut = System.getenv("FIELD_INDEPENDENT_OUT") ?: layout.projectDirectory.dir("evidence").asFile.absolutePath
tasks.withType<Test> {
    maxHeapSize = "2g"
    filter {
        isFailOnNoMatchingTests = true
        includeTestsMatching("sh.dui.fieldreplay.IndependentTest")
    }
    systemProperty("fieldindependent.out", replayOut)
    systemProperty("fieldindependent.plan", "$replayOut/plan.json")
    testLogging {
        events("passed", "failed", "skipped")
        showStandardStreams = true
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}
