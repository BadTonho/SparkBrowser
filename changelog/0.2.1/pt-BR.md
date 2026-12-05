# Spark 0.2.1

## Correções

- Corrigido o Spark fechando sem deixar rastro quando aberto com um argumento `--profile`, `--erase-profile` ou de janela privada inválido: agora ele grava o motivo no log de erros e fecha.
- Corrigidos os avisos de travamento no log de erros que não diziam nada sobre o que o app fazia quando a interface parava de responder logo depois de abrir: agora eles listam as etapas da inicialização e o carregamento da interface, e dizem quando ela travou antes do primeiro comando.
