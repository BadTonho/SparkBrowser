# Canais de versão e atualizações

Abra **Settings → About & Updates** para consultar a versão em execução, escolher **Stable** ou **Beta**, verificar atualizações e ler as notas. A versão instalada para Windows x64 e o AppImage do Linux x64 consultam uma vez ao abrir. Falhas na inicialização aparecem nesse painel sem interromper a navegação. Builds nativos de desenvolvimento e teste isolados, as cópias portáteis (o zip do Windows e o arquivo compactado do Linux), o Spark instalado por um pacote `.deb` ou `.rpm` e outras plataformas podem salvar a preferência de canal, mas não podem verificar nem instalar atualizações. A prévia no navegador não pode salvar a preferência.

Abra **Configurações → Changelog** para ler as notas de versão de cada versão, da mais recente para a mais antiga, no idioma da interface (inglês se a versão não tiver tradução). A versão mais recente começa expandida e a versão em uso é destacada. As notas vêm dentro do app, a partir da pasta `changelog/` na raiz, então funcionam offline, não fazem nenhuma requisição de rede e são exibidas como texto simples. Cada arquivo é um pedaço pequeno e separado da interface, lido só quando a seção abre e só no idioma da interface, então a janela de configurações não cresce a cada versão. A categoria também aparece ao pesquisar nas configurações por "changelog", "notas de versão" ou "novidades".

Stable aceita tags publicadas como `v1.0.0`. Beta também aceita `v1.1.0-beta.1`, marcada como pré-lançamento no GitHub, e versões estáveis mais novas. A ordenação SemVer coloca `beta.10` depois de `beta.2`, e `1.1.0` depois de `1.1.0-beta.10`. Rascunhos, tags não suportadas e marcações de pré-lançamento inconsistentes são excluídos. Erros de paginação e limites da API são informados em vez de indicar que a instalação está atualizada.

Os canais compartilham a instalação e os dados locais. A primeira execução adota o canal da versão instalada; depois, a preferência é preservada. Trocar de uma beta mais nova para Stable aguarda uma estável superior e nunca rebaixa o aplicativo nem o banco. Não há sincronização em nuvem nem login no GitHub.

## Atualizações automáticas

**Configurações → Sobre e atualizações → Atualizar automaticamente** vem **ativada por padrão** (inclusive em perfis existentes). Quando a verificação ao iniciar encontra uma atualização, o Spark a baixa e verifica em segundo plano, sem perguntar. Quando ela está pronta, o aviso no topo da janela e as configurações mostram **Reiniciar para atualizar**. Pressione para instalar agora; a revisão normal ao fechar ainda aparece se uma página tiver formulário editado, mídia tocando ou download. Se ninguém pressionar, a atualização é instalada na próxima vez que o Spark abrir.

Para isso, o instalador verificado também é salvo na pasta do perfil (`updates/staged`) junto com o manifesto da versão. Na próxima inicialização, antes de restaurar a sessão anterior, o Spark confere se o arquivo ainda é mais novo que a versão em execução, pertence ao canal atual e tem assinatura válida, apaga o arquivo e executa o instalador, que reinicia o Spark na nova versão. Os arquivos são apagados antes de o instalador rodar, então um instalador que falha nunca é repetido a cada inicialização, e uma assinatura inválida ou uma versão mais antiga é ignorada. Janelas privadas nunca instalam. Como o marcador de execução ainda não foi alterado, a reinicialização não é tratada como queda e a sessão é restaurada normalmente.

Desativar a opção volta ao fluxo manual descrito abaixo e apaga uma atualização salva. Trocar de canal também a apaga. A caixa é uma preferência local e não entra nos backups. As atualizações continuam sendo verificadas quando o Spark abre (e com **Verificar atualizações**), então um navegador mantido aberto por dias encontra a próxima atualização na próxima inicialização.

Uma atualização disponível exibe um aviso que pode ser adiado. **Download update** baixa e verifica sem instalar. **Install and restart** exige confirmação. Formulários alterados e mídia em reprodução exigem confirmação adicional; downloads ativos ou na fila precisam terminar ou ser cancelados. Notas pendentes precisam salvar com sucesso, gravações de navegação são concluídas e a sessão é persistida antes de instalar. Falhas preservam a instalação em execução e permitem tentar novamente. Formulários, rolagem e mídia são perdidos ao reiniciar.

O Rust consulta releases públicas de `BadTonho/SparkBrowser`, valida a tag, o manifesto e a URL do instalador e usa o atualizador oficial do Tauri. Os pacotes precisam de assinatura válida vinculada à versão anunciada. Com as atualizações automáticas desativadas, os bytes do instalador ficam em memória até instalar, mudar de canal ou sair; reiniciar exige baixar novamente. Com elas ativadas, o instalador verificado também é mantido em disco, como descrito acima. Somente a WebView local `main` pode executar comandos de atualização do aplicativo e receber seus eventos. Não são concedidas permissões IPC diretas do plugin updater.

## Linux: o AppImage

No Linux só o **AppImage** se atualiza sozinho, com o mesmo fluxo do Windows: consulta ao abrir, download e verificação em segundo plano, **Reiniciar para atualizar** ou instalação na próxima abertura. O Spark sabe que roda como AppImage pelo próprio tipo de pacote e pela variável `APPIMAGE` que o AppImage define, que indica o arquivo a substituir. A atualização precisa ser um `.AppImage` da mesma release do GitHub, listado como `linux-x86_64-appimage` no `updater.json`, com o `.sig` publicado e uma assinatura ligada à versão.

Instalar grava o AppImage novo por cima do arquivo antigo (o antigo fica guardado até o novo ser gravado e volta se a gravação falhar). Por isso o arquivo precisa estar numa pasta em que você possa escrever, como `~/Applications`; um AppImage numa pasta do sistema não consegue se atualizar e avisa. Substituir o arquivo não fecha nem reabre o Spark, como o instalador do Windows faz, então o Spark faz isso: roda a mesma limpeza de saída, abre o arquivo AppImage de novo e encerra. O processo novo espera o antigo terminar antes de abrir o perfil.

Um `.deb` ou `.rpm` pertence ao gerenciador de pacotes do sistema, então o Spark não o substitui: quem atualiza é o gerenciador (veja as seções abaixo), ou baixe o pacote novo na página de releases. O arquivo portátil também não se atualiza sozinho.

## Linux: Debian e Ubuntu pelo APT

Instalar o `.deb` (a partir da 0.2.0) também adiciona o repositório APT do Spark, então as releases estáveis seguintes chegam com `sudo apt update && sudo apt upgrade` ou pelo atualizador do sistema. O repositório são os arquivos da última release do GitHub, assinados com uma chave que o pacote instala:

- `/etc/apt/sources.list.d/spark-browser.sources`
- `/usr/share/keyrings/spark-archive-keyring.asc`

Para desligar, acrescente a linha `Enabled: no` ao primeiro arquivo; as atualizações a mantêm. Não apague só o arquivo, porque a próxima atualização o cria de novo. Remover o Spark o remove.

Limitações:

- Um `.deb` anterior à 0.2.0 não adiciona o repositório: instale um mais novo à mão uma vez.
- Betas não chegam pelo APT. Um `.deb` beta instalado à mão pode não passar para a release estável da mesma versão, porque o APT considera `0.2.0-beta.1` mais nova que `0.2.0`; ele passa na versão seguinte.
- Até uma release estável levar os arquivos do repositório (a 0.2.0 é a primeira), o `apt update` mostra um erro para esse repositório. Isso afeta quem instalar uma beta da 0.2.0 antes da estável.
- Um `apt update` feito durante a publicação de uma release pode falhar uma vez.

## Linux: Fedora pelo Copr

No Fedora, instale o Spark pelo repositório Copr dele e o sistema o mantém atualizado:

```bash
sudo dnf copr enable tonho/SparkBrowser
sudo dnf install spark-browser
```

Cada release estável chega ao repositório pouco depois de ser publicada (as betas não), e vem com o `dnf upgrade` ou pelo GNOME Software como qualquer outro programa. O pacote tem os mesmos arquivos do `.rpm` da release e o substitui se ele foi instalado à mão. Dentro do Spark essa cópia continua sendo um pacote do sistema, então **Verificar atualizações** diz que ela não se atualiza sozinha. Veja [Fedora: Copr](../contributing/releases.md#fedora-copr).

Consulte [releases assinadas localmente](../contributing/releases.md). Versões sem esse atualizador precisam de uma instalação manual inicial; no Linux, isso vale para todas as versões antes da 0.2.0.
