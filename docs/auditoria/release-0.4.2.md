# Release 0.4.2 - 23/12/2026

- O commit bab2c91 corrigiu exportações completas e transacionais, preservação de configuração, temas e cache local. O CI passou, mas o job de release foi pulado por não haver tag.
- Esta revisão sobe somente a versão e lockfile, changelog, referências de download e empacotamento. O aplicativo não teve mudanças adicionais.
- O CI usa dependências travadas, Clippy, testes e build Windows x64; gera ZIP, EXE avulso e SHA256SUMS.txt. Compara o hash do EXE contido no ZIP ao EXE independente e verifica tag/versão; não sobrescreve uma release existente.
- A release precisa ser verificada após o CI, baixando os três assets e comparando os hashes, inclusive o EXE do ZIP. Não considerar mero push como conclusão.
- Reversão de código: reverter o commit desta revisão; não sobrescrever ou apagar tags/releases públicas existentes. Se necessário, preparar outra versão corretiva.
