plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}
val chiave: String? = System.getenv("FIRMA_FILE")
android {
    namespace = "io.github.tachionx2.nostra"
    compileSdk = 36
    defaultConfig {
        applicationId = "io.github.tachionx2.nostra"
        minSdk = 28
        targetSdk = 36
        versionCode = (System.getenv("GITHUB_RUN_NUMBER") ?: "1").toInt()
        versionName = "0.1.$versionCode"
        // Senza la chiave definitiva l'app ha un altro nome: non si confonde con quella vera.
        if (chiave == null) applicationIdSuffix = ".prova"
    }
    if (chiave != null) signingConfigs.create("firma") {
        storeFile = file(chiave)
        storePassword = System.getenv("FIRMA_PASSWORD")
        keyAlias = "nostra"
        keyPassword = System.getenv("FIRMA_PASSWORD")
    }
    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("firma") ?: signingConfigs.getByName("debug")
            isMinifyEnabled = false
        }
    }
    // L'interfaccia e' la stessa del PC.
    sourceSets["main"].assets.srcDirs("../../web")
    androidResources { noCompress += listOf("wasm", "zip", "whl") }
    // Il motore AI e' un programma: Android lo esegue solo se estratto dall'APK.
    packaging { jniLibs { useLegacyPackaging = true; keepDebugSymbols += "**/libllama-server.so" } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    lint { checkReleaseBuilds = false }
}
kotlin { jvmToolchain(17) }
dependencies {
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.webkit:webkit:1.13.0")
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
}
