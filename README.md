<p align="center">
  <img src="assets/omnimind_logo.jpg" alt="OmniMind Logo" width="140" />
</p>

<h1 align="center">OmniMind</h1>

<p align="center">
  <strong>One Interface. Infinite Intelligence.</strong><br/>
  A local-first native Android AI chat client powered by an embedded Rust routing, failover, and monthly quota engine.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Android%20(arm64--v8a)-E51923?style=flat-square" alt="Platform" />
  <img src="https://img.shields.io/badge/UI-Kotlin%20%2B%20Jetpack%20Compose-1C1C26?style=flat-square" alt="UI" />
  <img src="https://img.shields.io/badge/Core-Rust%20(JNI)-1C1C26?style=flat-square" alt="Core" />
  <img src="https://img.shields.io/badge/Status-Under%20Development-F59E0B?style=flat-square" alt="Status" />
</p>

---

> [!NOTE]
> **Project Status — Under Active Development**
> - **Text-to-Text AI chat is completely working**, including real-time SSE streaming, automatic multi-provider failover, per-model monthly token & request budgets, encrypted key management, and response attribution analysis.
> - **Image & File attachments** are actively being refined across providers (works best with multimodal providers like Google Gemini and OpenRouter Vision/PDF models; some upstream preview endpoints such as NVIDIA NIM may return transient `503` safety-filter errors on images).

---

## Download APK

Pre-built Android APK (`arm64-v8a`) is available directly in this repository:

- **[Download `OmniMind-v0.1.0-debug.apk`](resources/OmniMind-v0.1.0-debug.apk)**

Enable **Install from unknown sources** on Android 8.0+ (API 26+) to install the APK directly on your device.

---

## Overview

**OmniMind** brings multi-provider LLM routing, automatic fallback chains, and monthly quota management directly to your Android phone—inspired by desktop routers like [FreeLLMApi](https://github.com/tashfeenahmed/freellmapi), built natively for mobile without exposing any local `/v1` HTTP proxy server.

All API keys, routing rules, usage counters, and chat histories stay **100% on-device** inside an encrypted SQLite database whose AES-256-GCM master key is hardware-backed by **Android Keystore**.

<p align="center">
  <img src="assets/omnimind_splash.jpg" alt="OmniMind Splash Screen" width="260" />
</p>

---

## Key Features

### 1. Chat Interface
- **Real-Time Streaming:** Token-by-token SSE streaming across OpenAI-compatible and Google Gemini endpoints.
- **Target Flexibility:** Use **Auto** routing, pick a named **Fallback Chain**, or pin any specific model directly from the chat header.
- **Response Attribution:** Every assistant reply displays a clickable badge showing the winning **Provider · Model**, latency, and fallback count, with an expandable attempt-by-attempt trace.
- **Attachments (In Development):** Attach images, PDFs, audio, or text/code files (`TXT`, `MD`, `CSV`, `JSON`, `PY`, `KT`, `RS`, etc.) directly from the composer, with capability-aware routing.
- **Keyboard-Aware Layout:** The composer automatically rises cleanly above the soft keyboard.

### 2. Keys Tab (Encrypted API Key Vault)
- **Clean Provider View:** Displays only providers for which you have added at least one key, with an **Add Key** picker for all 19 supported providers.
- **Hardware-Backed Security:** Keys are encrypted via **AES-256-GCM** using a master key stored in **Android Keystore**.
- **Multi-Key Rotation & Health Checks:** Add multiple keys per provider with live **Test** verification, automatic rotation, and cooldown recovery.
- **Live Model Discovery:** Saving a key automatically syncs available models (filtering `:free` / `$0` pricing on OpenRouter and `generateContent` models on Gemini).

### 3. Models & Monthly Quota
- **Available Models Only:** Lists models from your connected providers with **Images**, **Files / PDF**, **Audio**, **Video**, **Coding**, **Reasoning**, and **Fast** filters.
- **Input Modality Badges:** Clearly labels which models accept `Text`, `Images`, `Files / PDF`, `Audio`, and `Video`.
- **Monthly Budget & Rate-Limit Guardrails:** Configure monthly token budgets, monthly request budgets, `RPM`, `RPD`, global soft-cap deprioritization (`50%–100%`), and billing cycle reset day (`1–28`) with interactive sliders.

### 4. Routing Strategy & Fallback Chain
- **5 Routing Strategies:**
  - **Balanced:** 50% reliability · 25% speed · 25% intelligence + soft-cap budget penalty
  - **Fastest:** Prioritizes lowest TTFT & highest speed tier
  - **Smartest:** Prioritizes highest capability & reasoning tier
  - **Most Reliable:** Prioritizes historical success rate & zero cooldowns
  - **Manual Priority:** Strictly follows your custom top-to-bottom fallback order
- **Scoped Fallback Chains:** Chains (`Default Auto`, `Coding`, `Fast`, `Reasoning`) dynamically show and route only across enabled models from your configured providers, with live route preview for the next request.
- **Resilient Failover:** Automatically falls back on `429` rate limits, `5xx` errors, timeouts, exhausted budgets, or `404`/`410` EOL models (auto-disabling dead models without penalizing healthy API keys).

### 5. Analysis Tab
- Know exactly **which model and provider responded** to every prompt.
- View total requests, success rate, fallback trigger count, input/output token totals, average latency, TTFT, per-model/provider response share bars, and full request logs.

---

## Supported Providers (19)

| Provider | Adapter | Notes |
| :--- | :--- | :--- |
| **Google Gemini** | Gemini Native | Multimodal (`Text`, `Images`, `Files/PDF`, `Audio`, `Video`) |
| **Groq** | OpenAI-Compatible | Ultra-fast LPU inference |
| **Cerebras** | OpenAI-Compatible | High-speed Llama & Qwen inference |
| **Mistral AI** | OpenAI-Compatible | Mistral & Codestral models |
| **OpenRouter** | OpenAI-Compatible | Auto-syncs `:free` / zero-cost models |
| **NVIDIA NIM** | OpenAI-Compatible | Hosted Llama, DeepSeek, Nemotron, Qwen |
| **GitHub Models** | OpenAI-Compatible | GPT-4o, GPT-4o Mini & open models |
| **HuggingFace Inference** | OpenAI-Compatible | Inference Router models |
| **Cloudflare Workers AI** | OpenAI-Compatible | Requires Account ID + API token |
| **Together AI** | OpenAI-Compatible | Llama Turbo & Vision models |
| **SambaNova Cloud** | OpenAI-Compatible | Fast Llama & DeepSeek inference |
| **Fireworks AI** | OpenAI-Compatible | Serverless open-weights inference |
| **DeepSeek** | OpenAI-Compatible | DeepSeek V3 & R1 Reasoner |
| **xAI (Grok)** | OpenAI-Compatible | Grok 3 Mini & Grok 2 Vision |
| **Alibaba Qwen (DashScope)** | OpenAI-Compatible | Qwen Plus & Qwen2.5 VL |
| **Zhipu AI (GLM)** | OpenAI-Compatible | GLM-4 Flash & GLM-4V Flash |
| **Moonshot AI (Kimi)** | OpenAI-Compatible | Kimi models |
| **Cohere** | OpenAI-Compatible | Command A & Command R+ |
| **Perplexity AI** | OpenAI-Compatible | Sonar search-grounded models |

---

## Architecture

```text
OmniMind/
├── android/                  # Kotlin + Jetpack Compose (Material 3) UI & Keystore vault
├── rust/
│   ├── omnimind-core/        # SQLite storage, AES-256-GCM vault, router, quota & adapters
│   └── omnimind-ffi/         # JNI bridge (libomnimind_ffi.so) & Tokio async runtime
├── assets/                   # App logo & splash artwork
└── resources/                # Pre-built Android APK releases
```

---

## Build From Source

### Prerequisites
- **Rust** (`1.80+`) with `aarch64-linux-android` target and `cargo-ndk`
- **Android SDK** (API 35) & **Android NDK** (`27.x`)
- **JDK 17+**

### 1. Run Rust Tests & Lints
```powershell
cd rust
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

### 2. Cross-Compile Rust JNI Library (`arm64-v8a`)
```powershell
rustup target add aarch64-linux-android
cargo install cargo-ndk
cd rust
cargo ndk -t arm64-v8a -o ..\android\app\src\main\jniLibs build --release --package omnimind-ffi
```

### 3. Build Android Debug APK
```powershell
cd android
.\gradlew.bat assembleDebug
```
The compiled APK will be output to `android/app/build/outputs/apk/debug/app-debug.apk`.
