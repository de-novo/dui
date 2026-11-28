plugins {
    id("com.android.application") version "8.7.3"
    id("org.jetbrains.kotlin.android") version "2.0.21"
    id("org.jetbrains.kotlin.plugin.compose") version "2.0.21"
}

// Pins checked against public Google Maven on 2026-11-29, with no credentials.
// compose-bom 2024.10.01 POM resolves ui, foundation, animation, and ui-test to 1.7.5.
// navigation 2.8.5 POMs declare compose 1.7.2 and fragment-ktx 1.6.2.
// recyclerview 1.3.2 is the stable line whose POM stays on core 1.7.0.
// activity-compose 1.9.3 matches experiments/style-wrapper-round2/android.
android {
    namespace = "sh.dui.listnav"
    compileSdk = 34
    defaultConfig {
        applicationId = "sh.dui.listnav"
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
    implementation(platform("androidx.compose:compose-bom:2024.10.01"))
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.animation:animation")
    implementation("androidx.navigation:navigation-compose:2.8.5")
    implementation("androidx.navigation:navigation-fragment:2.8.5")
    implementation("androidx.fragment:fragment-ktx:1.6.2")
    implementation("androidx.recyclerview:recyclerview:1.3.2")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.16.1")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}

dependencyLocking {
    lockAllConfigurations()
}

val listnavOut = System.getenv("LISTNAV_OUT") ?: layout.projectDirectory.dir("evidence").asFile.absolutePath
tasks.withType<Test> {
    maxHeapSize = "2g"
    systemProperty("listnav.out", listnavOut)
    systemProperty("listnav.plan", "$listnavOut/plan.json")
    testLogging {
        events("passed", "failed", "skipped")
        showStandardStreams = true
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}
