# Atualização local do TokForge: biblioteca e preferências

**Base:** commit `277d0bb`, na pasta original. Esta rodada concentra-se na parte que precisa funcionar sem o site: conservar dados e preferências e não fazer trabalho de disco desnecessário. Não é uma publicação no GitHub.

| Situação | Resultado da atualização |
| --- | --- |
| Biblioteca maior que uma página da interface | O exportador percorre um snapshot SQLite em fluxo. JSON e CSV incluem todos os vídeos; no JSON, filas, criadores e vínculos com coleções também não dependem dos limites da interface. Nomes exclusivos evitam que dois exports no mesmo segundo se substituam. A saída final aparece apenas depois de concluir a escrita. |
| Importação repetida ou interrompida por erro no banco | O importador do JSON oficial aplica as alterações em uma transação, informa o erro em vez de deixar metade dos favoritos importados e não conta de novo um favorito que já existia. |
| `config.toml` inválido ou salvo sem mudanças | Se o arquivo for inválido, o launcher usa padrões temporários e recusa a gravação por cima dele. Corrija o TOML antes de salvar. Sem alteração, o conteúdo fica intacto. Em uma alteração real, a gravação usa um temporário no mesmo diretório; comentários e formatação podem mudar. Ao criar ou excluir um preset, a interface avisa quando a alteração só foi aplicada na sessão. |
| Editor salva o tema em várias etapas | O monitor de CSS agrupa a sequência de eventos e recarrega o estado final. Os temas embutidos continuam disponíveis sem a pasta de temas; um arquivo CSS já customizado não deve ser substituído na inicialização. |
| Perfil com nome Unicode ou diretórios que apontam para outro local | A classificação de caminhos não corta texto UTF‑8 no meio de um caractere. A medição e a limpeza do cache ignoram os links/junções contemplados pelos testes. |

**Limites dos formatos.** O CSV contém linhas de vídeo; não é uma cópia de todas as tabelas. O JSON do TokForge exporta parte estruturada da biblioteca, mas não é o JSON oficial que seu importador espera. Não use esse par de funções como restauração integral de banco. O `.base` do Obsidian continua sendo uma definição de visualização. O backup compactado legado não foi alterado ou testado nesta rodada. Em especial, não foi demonstrado que ele preserva todas as escritas concorrentes em modo WAL.

## Verificação
No Windows, passaram **18 testes** dos quatro módulos alterados: 3 de cache, 7 de configuração, 4 de biblioteca e 4 de temas. São testes Rust com arquivos e bancos sintéticos, não uma medição do feed. O Clippy integrado também passou com warnings tratados como erros.

- Um banco com **301 vídeos, 103 itens na fila e 104 criadores** foi exportado sem os cortes antigos de 250/100; o JSON conservou dois vínculos do mesmo vídeo com coleções diferentes.
- Um erro SQLite introduzido durante uma importação não deixou favoritos pela metade. Ao repetir uma importação concluída, o contador registrou zero mudanças. A publicação do arquivo de exportação também foi coberta em falha e em conflito de nome.
- A verificação de configuração cobre a recusa de sobrescrever um TOML inválido. Os testes locais de temas e cache usam diretórios temporários, sem percorrer perfis pessoais.

O executável Windows compilado foi iniciado em um diretório temporário por três entradas reais da CLI: `--help`, `--print-config` e `--list-themes`. Os três CSS padrão foram criados, a configuração sintética permaneceu idêntica byte a byte e nenhuma pasta de dados foi criada.

A interface nativa com WebView2, a reprodução em um feed ao vivo, o login e as integrações de mídia não fazem parte dessa medição. Não foi necessário usar uma sessão do TikTok nem o banco de um perfil real. Os números de FPS, memória ou tamanho de executável publicados para versões anteriores não são um benchmark desta rodada.

## Próxima prioridade

Validar um backup restaurável sob escritas SQLite concorrentes e, depois, medir o tempo de resposta da interface em exportações grandes. O uso de streaming reduz a necessidade de acumular a biblioteca inteira na memória, mas não transfere o trabalho da chamada para uma tarefa de fundo.

## Reversão sem apagar dados

1. Na pasta do projeto, rode `git log --oneline -- docs/auditoria/update-local.md` e localize o commit que introduziu este relatório. Revise-o com `git show --stat HASH` (substitua `HASH` pelo identificador).
2. Com a árvore de trabalho limpa, rode `git revert HASH`. Isso cria um commit inverso; não reescreve o histórico. Não use `git reset --hard` nem remova a pasta de dados.
3. Recompile se for trocar o executável. Reverter fontes não desfaz exportações, importações ou alterações em um perfil. Para recuperar dados anteriores, use uma cópia íntegra do banco e da configuração feita antes da alteração; não tente reconstruí-los a partir do CSV.

Os READMEs em inglês e português agora recomendam Rust stable, sem prometer uma versão mínima não verificada. O roteiro histórico permanece em `PROGRESS.md` e nos READMEs. Instalador assinado, WebGPU e expansões do SDK não foram implementados nesta rodada.
