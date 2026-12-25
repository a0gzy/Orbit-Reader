import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
}

// The repository root: the Cargo workspace with the shared Rust core.
val workspace: File = rootProject.projectDir.parentFile
val rustLibs = layout.buildDirectory.dir("rust/jniLibs")
val rustBindings = layout.buildDirectory.dir("rust/kotlin")
val carriedWords = layout.buildDirectory.dir("words")
val abis = listOf("arm64-v8a", "x86_64")

// Settings of this machine that stay out of the repository.
val local = Properties().apply {
    rootProject.file("local.properties").takeIf { it.isFile }?.inputStream()?.use { load(it) }
}

// One version for every platform: the version of the Windows app in the
// root Cargo.toml. versionCode grows with it: 0.3.0 is 300, 1.2.3 is 10203.
// `-PtryVersion=0.6.1` gives another one to a build with which an update is tried.
val appVersion: String = providers.gradleProperty("tryVersion").orNull
    ?: Regex("""(?m)^version\s*=\s*"([^"]+)"""")
        .find(File(workspace, "Cargo.toml").readText())?.groupValues?.get(1)
    ?: error("No version in Cargo.toml")
val appVersionCode: Int = appVersion.split(".", "-").take(3)
    .map { it.toIntOrNull() ?: 0 }
    .let { (major, minor, patch) -> major * 10000 + minor * 100 + patch }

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
        versionCode = appVersionCode
        versionName = appVersion
        // The app's Dropbox client id (a public PKCE client id, not a secret),
        // read from local.properties so it stays out of the repository.
        buildConfigField("String", "DROPBOX_APP_KEY", "\"${local.getProperty("dropbox.appKey", "")}\"")
        // The app's client at Google, of the type for devices without a keyboard. Google calls its second half a secret and says itself that an
        // app cannot keep it. Without both the app knows no Google Drive.
        buildConfigField("String", "GOOGLE_CLIENT_ID", "\"${local.getProperty("google.deviceClientId", "")}\"")
        buildConfigField("String", "GOOGLE_CLIENT_SECRET", "\"${local.getProperty("google.deviceClientSecret", "")}\"")
        ndk {
            abiFilters += abis
        }
    }

    // The permanent key of the app: kept outside the repository, named in
    // local.properties. Every update must be signed with it, or Android refuses
    // to install it over the previous version.
    val release = local.getProperty("signing.storeFile")?.let { path ->
        signingConfigs.create("release") {
            storeFile = file(path)
            storePassword = local.getProperty("signing.storePassword")
            keyAlias = local.getProperty("signing.keyAlias")
            keyPassword = local.getProperty("signing.storePassword")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = release
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    sourceSets {
        getByName("main") {
            jniLibs.directories += rustLibs.get().asFile.absolutePath
            kotlin.directories += rustBindings.get().asFile.absolutePath
            resources.directories += carriedWords.get().asFile.absolutePath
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

// The words of the interface lie beside the three programs: the app carries those that it shows, as /text/ru/ui.json and so on.
val carryWords = tasks.register<Sync>("carryWords") {
    description = "Takes the words of the interface along"
    from(File(workspace, "text")) {
        include("books.json", "*/ui.json", "*/core.json", "*/cloud.json", "*/app.*.json")
    }
    into(carriedWords.map { it.dir("text") })
}

tasks.named("preBuild") {
    dependsOn(uniffiBindgen, carryWords)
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
