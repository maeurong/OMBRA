# Issue tracker: GitHub

Spec, ticket e mappe wayfinder di OMBRA sono issue GitHub di `maeurong/OMBRA`:
pubblicare sul tracker vuol dire creare una issue lì. Serve `gh` 2.94 o
successivo, perché prima mancano le opzioni per sub-issue e blocchi.

## Leggere

- **Una issue**: `gh issue view <n> --json number,title,url,body,labels,comments`.
  Fuori da un terminale `--comments` stampa i commenti senza il corpo.
- **Un numero può essere una issue o una PR**: lo stesso comando apre entrambe, e
  `url` dice quale delle due è.
- **Blocchi ancora aperti**:
  `gh api 'repos/{owner}/{repo}/issues/<n>' --jq .issue_dependencies_summary.blocked_by`.
  Con 0 la issue si può iniziare. Il campo `blockedBy` di `gh issue view` elenca
  anche i blocchi già chiusi.

## Scrivere

- **Sub-issue**: `gh issue create --parent <padre> ...`, oppure
  `gh issue edit <padre> --add-sub-issue <figlia>`.
- **Blocco**: `gh issue create --blocked-by <n>,<n> ...`, oppure
  `gh issue edit <figlia> --add-blocked-by <n>`. È la dipendenza nativa di
  GitHub, quella che si vede nell'interfaccia.
- **Chiusura**: prima `gh issue comment <n> --body "..."`, poi
  `gh issue close <n>`. Su una issue già chiusa `gh issue close --comment` perde
  il commento ed esce con 0.

## Pull requests as a triage surface

**PRs as a request surface: no.** `/triage` legge questa riga e smista solo le
issue. Per includere le PR di esterni scrivi `yes`, e copia qui i comandi della
sezione omonima di `issue-tracker-github.md`, nella skill
`setup-matt-pocock-skills`.

## Wayfinding operations

La **mappa** è una issue con l'etichetta `wayfinder:map`. I suoi **ticket** sono
le sub-issue con l'etichetta `wayfinder:research`, `wayfinder:prototype`,
`wayfinder:grilling` o `wayfinder:task`.

- **Frontiera**: i ticket aperti, senza assegnatario e senza blocchi aperti,
  nell'ordine della mappa. Se nessuno ha indicato un ticket, si prende il primo.

  ```bash
  gh api --paginate 'repos/{owner}/{repo}/issues/<mappa>/sub_issues' --jq '.[]
    | select(.state == "open" and (.assignees | length) == 0
        and .issue_dependencies_summary.blocked_by == 0
        and any(.labels[]; .name | startswith("wayfinder:")))
    | "#\(.number) \(.title)"'
  ```

  Il filtro sull'etichetta scarta le spec: anche una spec può essere sub-issue
  della mappa, come la [#64](https://github.com/maeurong/OMBRA/issues/64), ma è
  lavoro da fare, non una decisione da prendere.
- **Presa in carico**: `gh issue edit <n> --add-assignee @me`, prima di ogni
  altra scrittura.
- **Risoluzione**: la risposta in un commento, poi la chiusura, poi una riga con
  il link al ticket sotto `## Decisions so far` nella mappa.
