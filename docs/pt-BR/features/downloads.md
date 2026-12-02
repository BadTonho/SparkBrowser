# Downloads locais retomáveis

O gerenciador abre abaixo do botão da barra e mostra o progresso combinado em sua borda; veja [o painel flutuante](downloads-popover.md).

O gerenciador oferece Pausar, Retomar, Reiniciar, Cancelar e verificação SHA-256 opcional. Transferências por URL e seus arquivos parciais persistem localmente. Reiniciar o aplicativo restaura seu estado sem abrir conexões; a retomada é sempre explícita. Até duas operações executam simultaneamente, com no máximo 64 tarefas não concluídas, incluindo pausadas. **Configurações → Downloads → Perguntar onde salvar cada download** abre o diálogo nativo antes de cada download de página ou do painel por URL (veja [Configurações → Downloads](#configurações--downloads)). A opção começa ativada quando ainda não há valor salvo; cancelar o diálogo não cria tarefa nem arquivo parcial.

## Configurações → Downloads

- **Local** mostra a pasta em que os downloads são salvos quando o Spark não pergunta a cada vez, e **Alterar** abre um seletor de pasta. A pasta precisa existir e aceitar um arquivo novo (o Spark confere com um arquivo temporário curto, que remove). **Usar a pasta padrão** volta para a pasta Downloads do sistema. Se a pasta escolhida sumir ou deixar de aceitar gravação, os downloads voltam para a pasta do sistema e o log de erros explica o motivo. O diálogo de **Perguntar onde salvar** também abre nessa pasta. A escolha fica só neste computador e não entra nos backups, porque um caminho não faz sentido em outra máquina. Downloads já concluídos ficam onde estão.
- **Perguntar onde salvar cada download** (ligado por padrão) está descrito acima. Veio do Desempenho para cá.
- **Mostrar os downloads quando eles forem concluídos** (ligado por padrão) abre o painel de downloads quando um download que você viu em andamento termina. Só age na janela que você está usando e não abre para downloads antigos que apenas são carregados de novo.

Transferências por URL usam HTTP assíncrono, timeout de conexão de 20 segundos e de inatividade de leitura de 30 segundos, sem limite global enquanto houver progresso. Retomar exige ETag forte, a mesma URL final e `206 Content-Range` correspondente. Validadores fracos/ausentes, conteúdo alterado, intervalos ignorados e respostas inconsistentes exigem reinício explícito. As restrições atuais do shield e de redirecionamentos valem para cada nova requisição.

Os parciais ficam em `.spark-partials` dentro do diretório de destino escolhido. Checkpoints duráveis guardam a quantidade de bytes confirmados e o SHA-256 desse prefixo. Antes de retomar, o Spark recalcula o hash, rejeita dados danificados/ausentes e trunca qualquer trecho ainda não confirmado. Arquivos concluídos são publicados sem sobrescrever caminhos existentes. Se o nome escolhido já existir, o gerenciador acrescenta um sufixo numerado, como `relatorio (1).pdf`, e repete a verificação ao publicar para tratar corridas. O registro de finalização recupera interrupções entre publicar o arquivo e gravar a conclusão; o ID da tarefa impede registros duplicados no histórico. Parciais permanecem até conclusão ou cancelamento/reinício explícito. Limpar o histórico não apaga arquivos nem tarefas pausadas.

Um SHA-256 esperado opcional é conferido antes de concluir uma transferência por URL. Downloads concluídos também podem ser conferidos novamente com um hash esperado. A verificação executa fora do thread da interface; uma divergência nunca apaga um arquivo concluído. Hashes verificam integridade, não fazem varredura contra malware.

Downloads de páginas no Windows usam diretamente operações do WebView2 para progresso, pausa, retomada condicional e cancelamento. O seletor usa uma deferral do WebView2 antes de atribuir o caminho parcial à operação. Linux usa o evento de download do motor e a mesma política de destino escolhido, e acompanha o objeto de download do WebKitGTK para informar o progresso e cancelá-lo; o WebKitGTK não pausa nem retoma uma transferência, então essas ações não são oferecidas lá. Objetos COM permanecem no thread da interface e comandos validam a geração da WebView. Transferências nativas pausadas mantêm sua WebView de origem protegida. Uma operação do motor não pode ser recuperada após reiniciar o aplicativo; tarefas nativas interrompidas oferecem sua página de origem, sem repetir requisições autenticadas, POST ou blob pelo downloader por URL. Arquivos nativos concluídos continuam verificáveis.

### Segurança dos downloads

O controle deslizante de três posições em **Configurações → Downloads → Segurança dos downloads** define como o perfil trata tipos de arquivo de risco no Windows e no Linux. A trilha arredondada marca as posições e muda de cor conforme o nível: verde para Bloquear, amarelo para Perguntar e vermelho para Permitir. Arraste o controle ou use as setas do teclado quando ele estiver em foco. A configuração vale para downloads de páginas, links colados e downloads iniciados pelo Spark.

- **Bloquear arquivos de risco** cancela downloads de programas, instaladores e scripts e mostra o motivo na lista de downloads.
- **Perguntar antes de manter** é o padrão. O painel abre na janela de origem e oferece **Manter** e **Descartar**. A transferência pode terminar antes da pergunta. **Manter** vale só para aquele download, e **Descartar** remove o arquivo parcial. Downloads sem resposta são descartados ao reiniciar.
- **Permitir sem perguntar** salva esses arquivos sem o aviso por tipo do Spark. O Spark pede confirmação para ativar esse nível.

Os três níveis permitem baixar arquivos comuns. O Spark verifica extensões como `.exe`, `.msi`, `.ps1`, `.sh` e `.AppImage` no nome original, na sugestão disponível do servidor ou do motor e no nome escolhido para salvar. A verificação é por tipo de arquivo. O shield de privacidade, a verificação de checksum e as proteções externas continuam valendo. Ao mudar de nível, os avisos abertos continuam à espera de resposta. Escolher **Manter** com **Bloquear arquivos de risco** ativo descarta o arquivo pendente.

No Windows, todo download de página também é conferido direto no WebView2 a cada 5 segundos. Se os eventos de progresso ou de estado pararem de chegar, a lista volta a acompanhar a transferência real. Uma transferência que passa 30 segundos sem receber nada é registrada no log de erros como `native download stalled`.

Novos comandos e eventos são exclusivos da interface local. Os registros de transferências usam a migração nomeada `resumable-downloads-v1`, ficam fora dos backups e nunca são sincronizados com um servidor. Os testes redirecionam Downloads somente para o identificador nativo isolado, dentro do diretório de dados do cenário.

Execute `npm run test:native -- --case downloads` para reinício, igualdade dos bytes, intervalos/validadores inválidos, corrupção local, hashes e controles nativos Windows. Os testes Rust cobrem interpretação de intervalos, rollback do registro, conclusão idempotente, validação de caminhos e publicação sem colisões.
