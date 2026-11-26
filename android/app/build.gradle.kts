plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
}

// The repository root: the Cargo workspace with the shared Rust core.
val workspace: File = rootProject.projectDir.parentFile
val rustLibs = layout.buildDirectory.dir("rust/jniLibs")
val rustBindings = layout.buildDirectory.dir("rust/kotlin")
val abis = listOf("arm64-v8a", "x86_64")

android {
    namespace = "dev.orbit.reader"
    // The libraries need the API 37 headers; behaviour stays at targetSdk.
    compileSdk = 37
    compileSdkMinor = 2
    ndkVersion = "30.0.16248370"

    defaultConfig {
        applicationId = "dev.orbit.reader"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        ndk {
            abiFilters += abis
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }

    buildFeatures {
        compose = true
    }

    sourceSets {
        getByName("main") {
            jniLibs.directories += rustLibs.get().asFile.absolutePath
            kotlin.directories += rustBindings.get().asFile.absolutePath
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}

kotlin {
    jvmToolchain(21)
}

fun cargo(): String {
    val home = System.getenv("CARGO_HOME") ?: "${System.getProperty("user.home")}/.cargo"
    val exe = File(home, "bin/cargo.exe")
    return if (exe.isFile) exe.absolutePath else "cargo"
}

// Host build tools of the Windows GNU Rust toolchain live in the project.
fun Exec.rustEnvironment() {
    workingDir = workspace
    val devkit = File(workspace, "tools/w64devkit/bin")
    if (devkit.isDirectory) {
        val path = System.getenv("PATH") ?: System.getenv("Path") ?: ""
        environment("PATH", "$path${File.pathSeparator}${devkit.absolutePath}")
    }
}

val rustSources = files(
    File(workspace, "core/src"),
    File(workspace, "core/Cargo.toml"),
    File(workspace, "android/rust/src"),
    File(workspace, "android/rust/Cargo.toml"),
    File(workspace, "android/rust/uniffi.toml"),
    File(workspace, "Cargo.lock"),
)

val cargoNdk = tasks.register<Exec>("cargoNdk") {
    description = "Builds the Rust core for Android as liborbit.so"
    inputs.files(rustSources)
    outputs.dir(rustLibs)
    rustEnvironment()
    val ndk = androidComponents.sdkComponents.ndkDirectory
    doFirst {
        environment("ANDROID_NDK_HOME", ndk.get().asFile.absolutePath)
    }
    val command = mutableListOf(cargo(), "ndk")
    abis.forEach { command += listOf("-t", it) }
    command += listOf(
        "--platform", "26",
        "-o", rustLibs.get().asFile.absolutePath,
        "build", "-p", "orbit-ffi", "--release", "--locked",
    )
    commandLine(command)
}

val uniffiBindgen = tasks.register<Exec>("uniffiBindgen") {
    description = "Writes the Kotlin bindings of the Rust core"
    dependsOn(cargoNdk)
    inputs.files(rustSources)
    outputs.dir(rustBindings)
    rustEnvironment()
    commandLine(
        cargo(), "run", "-q", "-p", "orbit-ffi", "--features", "cli", "--locked",
        "--bin", "uniffi-bindgen", "--",
        "generate", rustLibs.get().file("arm64-v8a/liborbit.so").asFile.absolutePath,
        "--language", "kotlin", "--no-format",
        "--out-dir", rustBindings.get().asFile.absolutePath,
    )
}

tasks.named("preBuild") {
    dependsOn(uniffiBindgen)
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.activity.compose)
    implementation(libs.core.ktx)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.lifecycle.viewmodel.compose)
    implementation(libs.coroutines.android)
    implementation(libs.jna) {
        artifact {
            type = "aar"
        }
    }
    testImplementation(libs.junit)
}
