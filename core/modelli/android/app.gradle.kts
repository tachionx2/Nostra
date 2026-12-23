plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}
android {
    namespace = "@PAC@"
    compileSdk = 36
    defaultConfig {
        applicationId = "@PAC@"
        minSdk = 26
        targetSdk = 36
        versionCode = (System.getenv("GITHUB_RUN_NUMBER") ?: "1").toInt()
        versionName = "1.$versionCode"
    }
    val chiave = System.getenv("FIRMA_FILE")
    if (chiave != null) signingConfigs.create("firma") {
        storeFile = file(chiave)
        storePassword = System.getenv("FIRMA_PASSWORD")
        keyAlias = "app"
        keyPassword = System.getenv("FIRMA_PASSWORD")
    }
    buildTypes {
        release { signingConfig = signingConfigs.findByName("firma") ?: signingConfigs.getByName("debug") }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}
kotlin { jvmToolchain(17) }
