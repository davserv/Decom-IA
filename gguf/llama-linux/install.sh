#!/bin/bash
set -e

echo "Instalando..."

wget https://github.com/ggml-org/llama.cpp/releases/download/b9867/llama-b9867-bin-ubuntu-x64.tar.gz

tar -xvf llama-b9867-bin-ubuntu-x64.tar.gz

wget https://huggingface.co/LiquidAI/LFM2-350M-GGUF/resolve/main/LFM2-350M-Q5_K_M.gguf

mv LFM2-350M-Q5_K_M.gguf llama-b9867

rm llama-b9867-bin-ubuntu-x64.tar.gz

echo "⏳ Aguardando..."
sleep 2

cat << 'EOF' > llama-b9867/start.sh
#!/bin/bash

# Dê permissão de execução se necessário
chmod +x ./llama-server

# Execute o modelo
./llama-server -m LFM2-350M-Q5_K_M.gguf

EOF

clear

# CORES
RED='\033[0;31m'
GREEN='\033[0;32m'
BLUE='\033[1;34m'
CYAN='\033[1;36m'
YELLOW='\033[1;33m'
WHITE='\033[1;37m'
GRAY='\033[0;37m'
NC='\033[0m'

# BANNER
echo -e "${YELLOW}"

echo "
████  █████  ███   ███  █   █    ███  ███  
█   █ █     █     █   █ ██ ██     █  █   █ 
█   █ ████  █     █   █ █ █ █     █  █████ 
█   █ █     █     █   █ █   █     █  █   █ 
████  █████  ███   ███  █   █    ███ █   █
"
echo "         INSTALADOR DECOM IA"

echo -e "${NC}"

echo "Execute o comando abaixo:"

echo ""
echo "Entre na pasta do Projeto:"
echo "cd llama-b9867"
echo ""
echo "Em seguida execute o script de inicialização do servidor:"
echo "chmod +x start.sh && ./start.sh"
echo ""
echo "Depois de iniciar o servidor, abra outro terminal e execute o script do chat:"
echo "curl -fsSL https://raw.githubusercontent.com/davserv/Decom-IA/main/gguf/install.sh | bash"
echo ""
echo "ou acesse diretamente pelo navegador:"
echo "localhost:8080/"
echo ""