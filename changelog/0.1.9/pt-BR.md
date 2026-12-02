# Spark 0.1.9

## Novas funcionalidades

- Adicionado um controle deslizante para a segurança dos downloads, com trilha larga e arredondada, marcas de posição e coloração por nível (verde para Bloquear, amarelo para Perguntar e vermelho para Permitir).

- Adicionados botões à direita dos itens nos downloads para abrir o arquivo baixado, abrir o local do arquivo e copiar o link de download.
- Adicionada a opção de papel de parede animado Micro-ondas, mostrando comida (tigela, pizza ou pipoca) girando no prato dentro de um micro-ondas iluminado, com controles de vapor, luz interna e grade da porta.
- Backup expandido (formato v8) para incluir configurações completas de aparência, presets de papel de parede, regras de privacidade por site, histórico recente (últimos 90 dias, até 5.000 entradas), extensões instaladas (reinstalando automaticamente as da Chrome Web Store ao restaurar) e o cofre de senhas criptografado (ativado por padrão, mantendo todos os registros sempre cifrados com Argon2id + AES-256-GCM).

## Melhorias

- Downloads mostra o ícone embutido de arquivos `.exe` concluídos e prévias de imagens sem cortes, agora com suporte a WebP. Quando Poppler ou FFmpeg está instalado, também mostra a primeira página de PDFs ou o primeiro quadro de vídeos compatíveis.

- Listas de bloqueio de anúncios que falham ao atualizar agora são tentadas de novo em minutos, em vez de um dia depois, e uma lista fora do ar não segura mais as outras.
- Quando a barra de ferramentas está na barra lateral vertical, os botões de função da página (mídia, picture-in-picture, modo leitura, zoom e favorito) agora ficam em uma linha própria logo abaixo da barra de pesquisa, separados dela.
- Melhorada a legibilidade e o contraste do modo Vidro Líquido sobre páginas claras e escuras, e adicionado desfoque real do fundo na janela de downloads respeitando os ajustes de desfoque e opacidade das janelas.
- O cartão de prévia das guias agora acompanha o tema e o estilo de janela escolhidos (Fosco, Vidro, Vidro Líquido e Gelo, nos temas escuro e claro).
- Ocultado o botão do ChatGPT da lista de botões da barra em Configurações rápidas enquanto ele é preparado para um novo local, e aumentada a altura máxima do painel para exibir todas as opções sem rolagem.

## Correções

- Corrigido um aviso de erro indevido ao redimensionar a janela com abas horizontais, inclusive na tela dividida.

- Corrigido o encaixe de uma aba em segundo plano no seu próprio painel da tela dividida. Ela passa a ocupar o painel, e a página anterior continua no grupo de abas.

- Corrigida a proteção contra impressão digital que não valia dentro de quadros, o que permitia a uma página ler dados da placa de vídeo, do processador e da memória por meio deles.
- No Windows, corrigido o problema em que ligar ou desligar o escudo, o bloqueio de rastreadores ou a proteção contra impressão digital de um site não valia por completo numa aba já aberta.
- Corrigido o problema em que mudar a proteção de um site descartava o que estava em outras abas, como um texto digitado em um formulário, na próxima troca de aba.
- Corrigido o problema que impedia arrastar a janela pelas áreas vazias da barra lateral vertical quando a barra de pesquisa está posicionada nela.
- Corrigido o problema em que os painéis abertos de configuração de Sincronização e GitHub em Dados e backup deixavam vazar o texto dos cartões atrás deles nos modos Vidro e Vidro Líquido.
- Corrigido o aviso falso de "arquivo não encontrado" gravado no log de erros ao cancelar um download e, no Windows, downloads interrompidos pelo motor web agora registram o motivo (rede, servidor, disco etc.) no log de erros.
- No Windows, corrigidos os downloads de programas e outros tipos de arquivo perigosos (como o instalador do Minecraft) iniciados por uma página, que ficavam presos em 100% para sempre: o Spark agora pergunta se você quer manter ou descartar o arquivo, abrindo o painel de downloads com a pergunta.
- No Windows, um download de página cujo progresso para de chegar agora acompanha a transferência real, e uma transferência que passa 30 segundos sem receber nada é registrada no log de erros.
- Corrigido o Auto skip ads do YouTube que não funcionava quando as proteções do site ou o escudo global estavam desativados, além de anúncios puláveis, telas borradas de encerramento e anúncios sequenciais ("2 de 2") usando clique nativo confiável no Windows.
- Reduzidos avisos falsos no log de erros: a recusa por acesso negado nas listas da barra de tarefas do Windows agora é registrada apenas uma vez por sessão, e fechar ou hibernar uma guia durante a captura da prévia não gera mais aviso falso.
- Corrigida a falha `backup.invalid_preferences` nos backups locais automáticos e na sincronização na nuvem quando a opacidade das janelas estava em porcentagem (`30` a `100`).
- Endurecido o cofre de senhas e o preenchimento automático no backend e na interface: a exportação CSV agora respeita "Exigir Windows Hello sempre" e preserva segredos 2FA (TOTP), os backups do cofre preservam `require_hello` e validam cabeçalhos/IDs com rigor, segredos descriptografados são zerados da memória ao descartar, o preenchimento automático isola portas/subdomínios `www.`/campos invisíveis e autentica mensagens contra clickjacking, e bloquear o cofre limpa imediatamente chave de recuperação, listas de autofill e estado TOTP.
