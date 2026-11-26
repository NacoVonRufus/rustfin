# RustFin

[English](README.md) · **Français**

Application de bureau pour suivre le patrimoine d'une famille, mois après mois : comptes courants, livrets
réglementés, PEA, assurance-vie, épargne salariale, immobilier et prêts. Une fois par mois, vous notez le solde de fin
de mois de chaque compte ; RustFin en tire le patrimoine net, ce qui a bougé et qui détient quoi.

**Il ne se connecte jamais à votre banque** : ni identifiant bancaire, ni agrégateur, ni serveur, ni télémétrie. Vos
données restent dans un seul fichier sur votre ordinateur ([pourquoi c'est important](#pourquoi-rustfin-ne-se-connecte-jamais-à-votre-banque)).

![Tableau de bord de RustFin (famille d'exemple)](docs/screenshots/dashboard-light.png)

## Pourquoi RustFin ne se connecte jamais à votre banque

La plupart des applications de suivi de patrimoine demandent vos identifiants de banque en ligne, ou un consentement
DSP2 via un agrégateur, pour récupérer vos comptes automatiquement. RustFin fait volontairement l'inverse : vous lisez
chaque solde dans votre application bancaire et vous le saisissez, une fois par mois. Cela prend une dizaine de
minutes par mois et supprime toute une catégorie de risques.

**Aucun identifiant bancaire, nulle part**
- Vous ne saisissez jamais votre mot de passe bancaire, votre carte ni vos codes de double authentification dans
  RustFin : il n'y a rien à hameçonner, à stocker, à faire fuiter ou à réutiliser.
- Aucun agrégateur tiers ne garde d'autorisation permanente sur vos comptes, et aucun consentement n'est à renouveler
  tous les quelques mois.
- RustFin ne peut pas déplacer d'argent : aucun jeton ni aucune session d'API ne permet de lancer un virement ou un
  paiement, même si l'application ou votre ordinateur étaient compromis.

**Beaucoup moins de données à perdre**
- RustFin ne garde **qu'un nombre par compte et par mois**. Il n'enregistre jamais d'opérations : vos achats, où, chez
  qui, vos fiches de paie, vos dépenses de santé ou vos dons n'y figurent pas.
- Même si votre fichier de données fuitait, il montrerait des soldes, pas votre vie. C'est le principe de
  *minimisation des données* du RGPD : la donnée la plus sûre est celle qui n'a jamais été collectée.
- Pas besoin d'IBAN, de numéro de compte ni d'identifiant client : un compte est juste un nom que vous choisissez
  (« Livret A Claire ») et le nom de l'établissement.

**Pas de serveur, pas d'entreprise au milieu**
- Pas de compte RustFin, pas de cloud ni de serveur, aucune télémétrie, statistique d'usage, publicité ni pistage.
  Il n'existe aucune base d'utilisateurs à pirater, revendre ou réquisitionner, puisqu'aucun utilisateur n'est sur
  un serveur.
- Vos données tiennent dans un seul fichier SQLite sur votre disque. C'est un format ouvert : vous pouvez l'ouvrir
  avec n'importe quel outil SQLite, l'exporter en CSV et le sauvegarder où vous voulez.
- Si le projet s'arrêtait demain, l'application continuerait de fonctionner hors ligne, indéfiniment, avec tout votre
  historique.

**Rien qui casse**
- Pas de lecture automatique du site de la banque ni d'API qui casse quand votre banque refait son site, pas d'erreur
  « synchronisation impossible » ni de mois manquant.
- Fonctionne avec **n'importe quel** établissement, y compris ceux que les agrégateurs gèrent mal : épargne salariale
  (PEE / PERCOL), petits assureurs, comptes à l'étranger, crypto, estimation d'un bien.

**Une surface d'attaque réduite**
- L'interface tourne sous une Content-Security-Policy stricte : elle ne peut ni charger de script distant ni contacter
  un site web.
- L'application ne fait que deux appels réseau, et seulement quand vous le demandez :

| Quand | Vers où | Ce qui est envoyé |
|---|---|---|
| Vous cliquez sur *Mettre à jour depuis l'INSEE* dans *Paramètres › Inflation* | L'API publique de l'INSEE | Rien sur vous : un simple téléchargement de l'indice des prix public |
| Vous activez *Paramètres › Cloud* (désactivé par défaut) | **Votre propre** bucket Cloudflare R2 | Votre fichier de données, vers un bucket dont vous seul avez les clés |

Tout le reste reste sur votre ordinateur. Ce compromis est voulu : saisir vos soldes une fois par mois, c'est aussi
le moment où vous les regardez vraiment.

## Fonctionnalités

- **Saisie du mois en quelques minutes** : chaque mois part des soldes du mois précédent, vous ne changez que ce qui a
  bougé, avec des alertes en cas d'écart inhabituel.
- **Tableau de bord** : patrimoine net et son évolution, variation du mois et depuis janvier, répartition par classe
  d'actifs, qui détient quoi, dette restante, montants corrigés de l'inflation (IPC INSEE).
- **Produits d'épargne français** : Livret A, LDDS, LEP, PEL, CEL, PEA (remplissage mesuré sur les versements),
  assurance-vie et PEE / PERCOL avec plusieurs supports, comptes joints.
- **Placements** : versements et plus-values, projection sur 12 mois.
- **Immobilier et prêts** : estimations dans le temps, tableau d'amortissement, capital restant dû, valeur nette, coût
  total du prêt.
- **Confidentiel** : pas de compte à créer, aucune télémétrie. Toutes les données tiennent dans un seul fichier SQLite
  sur votre ordinateur.
- **Synchronisation facultative** vers *votre propre* bucket Cloudflare R2 pour plusieurs appareils. Elle est
  désactivée par défaut, et les modifications faites sur deux appareils sont fusionnées ligne par ligne.
- Thèmes clair et sombre, assistant de configuration au premier lancement, famille d'exemple pour découvrir.

| | |
|---|---|
| ![Saisie du mois](docs/screenshots/saisie.png) | ![Comptes](docs/screenshots/comptes.png) |
| ![Évolution du patrimoine, avec prévision sur 12 mois](docs/screenshots/dashboard-charts.png) | ![Variations mensuelles par compte](docs/screenshots/dashboard-heatmap.png) |
| ![Immobilier et prêts](docs/screenshots/immobilier.png) | ![Thème sombre](docs/screenshots/dashboard-dark.png) |

## Télécharger

La dernière version est dans **[Releases](https://github.com/NacoVonRufus/rustfin/releases/latest)** :

| Système | Fichier |
|---|---|
| Debian / Ubuntu | `RustFin_x.y.z_amd64.deb`, puis `sudo apt install ./RustFin_x.y.z_amd64.deb` |
| Fedora / openSUSE | `RustFin-x.y.z-1.x86_64.rpm` |
| Toute distribution Linux | `RustFin_x.y.z_amd64.AppImage`, puis `chmod +x` et lancez le fichier |
| Windows 10/11 | `RustFin_x.y.z_x64_en-US.msi` ou `RustFin_x.y.z_x64-setup.exe` |

Les installateurs Windows ne sont pas signés, donc SmartScreen peut afficher un avertissement : cliquez sur
**Informations complémentaires → Exécuter quand même**.

## Premier lancement

Un assistant (environ 3 minutes) décrit la famille, les comptes, le logement et le prêt. Vous pouvez aussi charger une
**famille d'exemple** (« Famille Martin ») pour découvrir l'application, puis la supprimer dans **Paramètres**.

## Où sont les données

| Quoi | Linux | Windows |
|---|---|---|
| Données | `~/.local/share/com.rustfin2.app/rustfin.sqlite` | `%APPDATA%\com.rustfin2.app\rustfin.sqlite` |
| Copies automatiques | `…/com.rustfin2.app/backups/` | `…\com.rustfin2.app\backups\` |
| Copie avant restauration | `…/com.rustfin2.app/rustfin.sqlite.bak` | `…\com.rustfin2.app\rustfin.sqlite.bak` |

Le chemin exact est affiché dans **Paramètres › Données**.

## Sauvegarde et restauration

- **Automatique** : à chaque démarrage, RustFin copie le fichier de données dans `backups/` et garde les 10 copies les
  plus récentes.
- **Exporter une sauvegarde** (Paramètres › Données) : enregistre une copie complète où vous voulez, par exemple sur
  une clé USB.
- **Restaurer une sauvegarde** : RustFin vérifie d'abord que le fichier est une sauvegarde RustFin intacte ; un
  fichier abîmé ou d'une autre application est refusé et vos données restent telles quelles. Les données remplacées
  sont gardées dans `rustfin.sqlite.bak`.
- **Exporter les soldes en CSV** : séparateur `;` et virgule décimale, prêt pour un tableur.

## Synchronisation facultative (Cloudflare R2)

Dans **Paramètres › Cloud**, saisissez l'adresse S3 de votre compte R2
(`https://<identifiant du compte>.r2.cloudflarestorage.com`), le nom du bucket et un jeton d'API « Object Read &
Write » limité à ce bucket. Tous les appareils qui utilisent les mêmes clés partagent les mêmes données.

- Les données vont uniquement dans votre bucket, jamais vers un serveur RustFin.
- Si la même valeur a changé sur deux appareils, le dernier à se synchroniser l'emporte.
- Il n'y a pas d'identifiant de connexion : **quiconque détient les clés peut lire les données**.
- Les clés sont enregistrées en clair dans `sync.json`, à côté du fichier de données (lisible seulement par votre
  utilisateur sous Linux), et ne sont jamais mises dans la base synchronisée.

## Construire depuis les sources

Prérequis : Rust stable, Node.js 22+, et sous Linux les bibliothèques de Tauri 2
(`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf`).

```sh
npm install
npm run tauri dev      # développement
npm run tauri build    # installateurs dans src-tauri/target/release/bundle/
```

Tests : `npm run check`, `npm run test:money` et `cargo test` (dans `src-tauri/`).

## Limites connues

- Euro uniquement, interface en français uniquement.
- Les prêts suivent leur tableau d'amortissement : pas de remboursement anticipé ni de taux variable.
- Un bien vendu se note avec une estimation à 0 € le mois de la vente.
- Un compte joint est réparti à parts égales entre ses titulaires.

## Avertissement

RustFin est un projet personnel, fourni tel quel. Ce n'est pas un conseil financier, et gardez vos propres
sauvegardes.

## Licence et crédits

[MIT](LICENSE) © NacoVonRufus.

- Police [Inter](https://rsms.me/inter/) : SIL Open Font License ([`static/fonts/inter/OFL.txt`](static/fonts/inter/OFL.txt)).
- Indice des prix à la consommation : [INSEE](https://www.insee.fr), sous Licence Ouverte / Etalab
  ([`src-tauri/src/cpi.csv`](src-tauri/src/cpi.csv)).
- [Apache ECharts](https://echarts.apache.org) : Apache-2.0.
