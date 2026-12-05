# Publicação no Flathub (planejada)

[English](../../en/roadmap/flathub.md)

Anotado em 2026-12-05. Nada foi implementado. Regras lidas nessa data nas páginas de [requisitos](https://docs.flathub.org/docs/for-app-authors/requirements) e de [envio](https://docs.flathub.org/docs/for-app-authors/submission) do Flathub; leia de novo antes de começar.

## Restrições

- **Material de IA:** código, documentação ou empacotamento gerados por IA precisam ser declarados, com as partes afetadas e a extensão, e os revisores podem recusar por isso. O manifesto do Flatpak **não** pode conter conteúdo gerado ou assistido por IA, e ferramentas de IA não podem abrir o pull request nem escrever seus commits, descrição ou respostas. Tudo isso é escrito por uma pessoa.
- **ID do aplicativo:** `org.spark.browser` exige o controle do domínio correspondente. Sem ele, usar a forma do GitHub, como `io.github.badtonho.SparkBrowser`, idêntica no manifesto e no MetaInfo.
- **Compilação do código-fonte:** sem rede durante a compilação; cada dependência do Cargo e do npm é declarada como fonte. O `.rpm` publicado não pode ser reempacotado.
- **Permissões:** o mínimo, usando portais onde existirem, cada uma explicada no pull request.

## A fazer

- [ ] Escolher o ID do aplicativo e conferir se o nome "Spark" não cria problema de marca ou de nome.
- [ ] Conferir se o isolamento de páginas do motor web funciona dentro do sandbox do Flatpak.
- [ ] Desligar o atualizador do próprio Spark na versão Flatpak.
- [ ] Escrever o manifesto à mão e gerar as listas de dependências.
- [ ] Adaptar o MetaInfo, o arquivo desktop, o ícone e a instalação da licença.
- [ ] Compilar, executar e passar o lint localmente.
- [ ] Preparar a declaração de uso de IA e enviar.
