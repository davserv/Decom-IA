<img src="https://raw.githubusercontent.com/davserv/Decom-IA/refs/heads/main/icon.png" min-width="150px" max-width="150px" width="150px" align="right" alt="">

# DECOM IA | É UM AGENTE SIMPLES DE IA QUE RODA NO SEU TERMINAL.

DECOM IA É UM AGENTE SIMPLES DE IA. APLICATIVO BY DEVELOPER DAVIDSONBPE...

----------


| [HOME](https://davserv.github.io/Decom-IA/) | [WINDOWS](https://davserv.github.io/Decom-IA/wind/) | [MULT.IA](https://davserv.github.io/Decom-IA/multia/) | [OLLAMA](https://davserv.github.io/Decom-IA/ollama/) | [GEMINI](https://davserv.github.io/Decom-IA/gemini/) | [LMSTUDIO](https://davserv.github.io/Decom-IA/lmstudio/) | [CLINE](https://davserv.github.io/Decom-IA/cline/) | [GITHUB](https://davserv.github.io/Decom-IA/github/) | [CEREBRAS](https://davserv.github.io/Decom-IA/cerebras/) | [MANUS](https://davserv.github.io/Decom-IA/manus/) | [GGUF](https://davserv.github.io/Decom-IA/gguf/) |


----------

### RODAR NO CODESPACES 

[![Open in GitHub Codespaces](https://github.com/codespaces/badge.svg)](https://codespaces.new/davserv/Decom-IA?quickstart=1)

--------


## instalação rápido llama.cpp em GGUF

### INSTALL - LINUX / MACOS / WSL2

```bash
curl -fsSL https://raw.githubusercontent.com/davserv/Decom-IA/main/gguf/llama-linux/install.sh | bash
```
--------

1. Baixar e descompaquitar llama.cpp (supondo Linux/Mac)

```bash
wget https://github.com/ggml-org/llama.cpp/releases/download/b9867/llama-b9867-bin-ubuntu-x64.tar.gz

tar -xvf llama-b9867-bin-ubuntu-x64.tar.gz
```

2. Baixar um modelo GGUF e mover na pasta llama-b9867, ex: LFM2 ou QWEN2 quantizado

```bash
wget https://huggingface.co/LiquidAI/LFM2-350M-GGUF/resolve/main/LFM2-350M-Q5_K_M.gguf

wget https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q2_k.gguf

mv LFM2-350M-Q5_K_M.gguf llama-b9867
```

3. Dê permissão de execução se necessário. Execute o modelo.

```bash
chmod +x ./llama-server
./llama-server -m LFM2-350M-Q5_K_M.gguf
```


4. O servidor iniciará e mostrará uma URL. A API estará em `http://localhost:8080/` ou api `http://localhost:8080/v1/chat/completions`.




## Abra um novo terminal e instale o chat.sh

```bash
curl -fsSL https://raw.githubusercontent.com/davserv/Decom-IA/main/gguf/install.sh | bash
```
### Autere o modelo para o que vc baixou...
-------

## 📌 execute este comando.

```bash
chmod +x chat.sh && ./chat.sh
```
--------

### IMG ILUSTRATIVA LINUX

[![Decom-IA](linux.jpg)](https://github.com/davserv/Decom-IA/)

--------


## Instalação Windows

Se você estiver no Windows, pode baixar os binários prontos do llamafile e executar o `llamafile.exe` dentro da mesma pasta.

```bash
https://github.com/mozilla-ai/llamafile/releases
```

```bash
.\llamafile.exe --server --model LFM2-350M-Q4_0.gguf
```
--------

### IMG ILUSTRATIVA WINDOWS

[![Decom-IA](wind.jpg)](https://github.com/davserv/Decom-IA/)

--------


## ✅ Compilando o `llama-server` com CMake

Dentro da pasta `~/workspace/llama.cpp`, siga estes passos:

### 1. Instale dependências (se necessário)
No Ubuntu/Debian:
```bash
sudo apt update
sudo apt install cmake build-essential
```

### 2. Crie uma pasta de build e configure o CMake
```bash
mkdir -p build
cd build
cmake .. -DBUILD_SHARED_LIBS=OFF
```
Isso prepara a compilação **apenas com CPU**. Se você tiver uma GPU NVIDIA e quiser aceleração CUDA, adicione `-DGGML_CUDA=ON` ao comando `cmake`. Mas como você está usando um modelo minúsculo (350M), a CPU sozinha é mais que suficiente.

### 3. Compile o servidor
```bash
cmake --build . --config Release --target llama-server -j$(nproc)
```
Aguarde alguns minutos. O executável `llama-server` será gerado dentro de `build/bin/`.

### 4. Copie o executável para a pasta do modelo (ou use caminho completo)
```bash
cp bin/llama-server ..
cd ..
```

Agora execute o servidor, **sem o `-ngl`** (que força uso de GPU; para CPU, remova ou use `-ngl 0`):
```bash
./llama-server -m LFM2-350M-Q4_0.gguf -c 4096 --host 0.0.0.0 --port 8080
```

O servidor iniciará e mostrará uma URL. A API estará em `http://localhost:8080/` ou api `http://localhost:8080/v1/chat/completions`.

------


## Abra um novo terminal e instale o chat.sh

```bash
curl -fsSL https://raw.githubusercontent.com/davserv/Decom-IA/main/gguf/install.sh | bash
```
### Autere o modelo para o que vc baixou...
-------

## 📌 execute este comando.

```bash
chmod +x chat.sh && ./chat.sh
```
--------

### DOAR COM

[![DOAR COM](https://img.shields.io/badge/DOAR%20COM-PagBank-blue.svg?logo=pagseguro&style=for-the-badge&logoColor=f5f5f5)](https://pag.ae/7Y3uUnhg8)

--------

<br />

## CONECTE-SE COM NÓS:

[<img height="30" src="https://img.shields.io/badge/YouTube-FF0000?style=for-the-badge&logo=youtube&logoColor=white" alt="davidsonbpe | YouTube" />][youtube]
[<img height="30" src="https://img.shields.io/badge/Instagram-E4405F?style=for-the-badge&logo=instagram&logoColor=white" alt="davidsonbpe | Instagram" />][instagram]
[<img height="30" src="https://img.shields.io/badge/CodePen-003333?style=for-the-badge&logo=codesandbox&logoColor=white" alt="davidsonbpe | CodePen" />][CodePen]
[<img height="30" src="https://img.shields.io/badge/Facebook-1877F2?style=for-the-badge&logo=facebook&logoColor=white" alt="davidsonbpe | Facebook" />][facebook]
<a href="mailto:dev7.capital366@passinbox.com" alt="Email">
<img height="30" src="https://img.shields.io/badge/Email-D14836?style=for-the-badge&logo=Minutemailer&logoColor=white" /></a>
<a href="https://br.pinterest.com/davidsonbpe/" alt="Pinterest">
<img height="30" src="https://img.shields.io/badge/Pinterest-FF0000?style=for-the-badge&logo=Pinterest&logoColor=white" /></a>

<br />

<a href="https://dav7.pages.dev/" align="right" alt="Visitor count">
<img height="30" src="https://raw.githubusercontent.com/davserv/d-framework/refs/heads/img-iso/count.svg" /></a>

<br />


<img src="https://img.shields.io/badge/20-1877F2?style=for-the-badge&logo=sharp&logoColor=white" width="50px">

[youtube]: https://www.youtube.com/channel/UCHqvw9v2Fp6o006lUskoigg/
[instagram]: https://www.instagram.com/davidsonbpe/
[facebook]: https://www.facebook.com/decomrradio/
[CodePen]: https://codepen.io/davidsonbpe/
