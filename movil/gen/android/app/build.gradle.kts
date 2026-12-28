import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("com.chaquo.python")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

// El Discord Social SDK, que cada uno se baja con su cuenta (ver movil/LEEME.md). Sin él, la app sale sin esa opción.
val discord = file("../../../../herramientas/discord/discord_partner_sdk.aar")

android {
    compileSdk = 37
    namespace = "app.fastify"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "app.fastify"
        minSdk = 29
        targetSdk = 37
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        buildConfigField("boolean", "MIRA", (System.getenv("FASTIFY_MIRA") == "1").toString())
        buildConfigField("boolean", "DISCORD", discord.exists().toString())
        // La versión de yt-dlp que va dentro, para saber cuándo hay que sacarla otra vez.
        buildConfigField("String", "YTDLP", "\"2026.12.12-1\"")
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
    }
    // Las librerías, comprimidas: el archivo que se pasa a un amigo pesa la mitad.
    packaging { jniLibs { useLegacyPackaging = true } }
    // La llave vive fuera del proyecto (ver movil/LEEME.md); sin ella, la versión final sale sin firmar.
    val llave = File(System.getProperty("user.home"), ".fastify/android.p12")
    signingConfigs {
        create("fastify") {
            if (llave.exists()) {
                storeFile = llave
                storePassword = File(llave.parentFile, "android.clave").readText().trim()
                keyAlias = "fastify"
                keyPassword = storePassword
            }
        }
    }
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            if (llave.exists()) signingConfig = signingConfigs.getByName("fastify")
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

chaquopy {
    defaultConfig { version = "3.13" }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    if (discord.exists()) implementation(files(discord))
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = file("tauri.build.gradle.kts"))
