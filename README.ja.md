# activeadmin

[English](README.md) | **日本語** | [ライブデモ](https://activeadmin-demo-0713.onrender.com/)

Loco 向けの管理フレームワークです。テーブルを Rust で記述するだけで、フロントエンドを書かずに管理画面が用意されます。

> 詳細なドキュメント(`docs/`)は現在英語のみです。リンク先は英語のページになります。

## 主な機能

- 一覧: 検索([関連レコードの名前での検索](docs/search-and-filters.md#search-everything)を含む)、フィルター、[ユーザーが追加する条件](docs/search-and-filters.md#conditions-a-person-adds)、[選択肢ごとの件数表示](docs/search-and-filters.md#how-many-each-choice-matches)、スコープ、並べ替え、自動更新、その場での編集
  - [列の集計](docs/lists.md#column-summaries)、[値の分布](docs/lists.md#column-distributions)
  - CSV / XLSX / JSON への[エクスポート](docs/import-export.md#export)
  - [列の配置](docs/lists.md#column-alignment-and-attributes)、[スコープごとの列](docs/search-and-filters.md#columns-per-scope)
- 一覧とレコードページでの[フィールド値のコピー](docs/fields.md#copying-a-field-value)
- [リレーションからのクイック作成](docs/relations.md#quick-creation): フォームから関連レコードを作成して選択
- [ポリモーフィック参照](docs/relations.md#polymorphic-belongs-to): リソース種別とレコードを選択
- [has-one パネル](docs/relations.md#has-one): 関連する 1 件のレコードを表示してリンク
- [フィールドの自動検出](docs/fields.md#discovering-fields): SeaORM のカラム情報からフィールドを宣言
- [計算値・関連値による並べ替え](docs/fields.md#sorting-by-computed-and-related-values): データベース側で並べ替え
- [フィールドオプション](docs/fields.md#options-for-booleans-text-dates-and-selects): カレンダー、真偽値、HTML テキスト、enum の選択肢
- [配列フィールド](docs/value-fields.md#arrays)、[エリアフィールド](docs/value-fields.md#areas)(GeoJSON の描画と表示)、[位置情報フィールド](docs/value-fields.md#locations)(座標の保存と地図表示)
- [計算されたレコードリンク](docs/value-fields.md#computed-record-links)、[hidden 入力](docs/fields.md#hidden-inputs)、[フィールド見出し](docs/fields.md#field-headings)
- [チェックボックスのグループとリスト](docs/choice-fields.md#checkbox-groups-and-lists)(JSON 値用)
- [国フィールド](docs/choice-fields.md#countries)(ローカライズされた名称と ISO コード)
- [アバターと Gravatar](docs/value-fields.md#avatars)、[外部画像フィールド](docs/value-fields.md#external-images)、[星評価](docs/value-fields.md#star-ratings)
- フォーム: バリデーション、[null として保存](docs/field-rules.md#saving-empty-values-as-null)、[ヒントと自動入力](docs/fields.md#field-hints-and-autofill)、[リアクティブフィールド](docs/field-rules.md#reacting-to-another-field)、リレーション、ファイルアップロード、リッチテキスト
- カスタムアクション、複数レコードの一括変更・削除、ゴミ箱、変更履歴
- サイドバーとヘッダーなしの[埋め込み一覧](docs/customization.md#embedded-tables)。アプリの iframe 向け
- リソース・レコード・行・フィールド単位の権限管理
- レコード、関連レコード、カスタムページのパンくずリスト
- [管理者向けの設定状況表示](docs/customization.md#configuration-status)
- ダッシュボード: 期間比較付きの指標、折れ線・面・縦棒・積み上げ・円・ドーナツグラフ、テーブル、リスト
  - [更新間隔とキャッシュの設定](docs/dashboard.md#refresh-and-cache-dashboard-cards)
  - [複数のダッシュボード](docs/dashboard.md#more-than-one-dashboard)
  - [最近の操作](docs/dashboard.md#my-recent-actions)
  - [リソースページ上の指標カード](docs/dashboard.md#cards-on-resource-pages)
  - [リソースページ周辺のスロット](docs/customization.md#slots)
  - 任意の言語で書けるカスタムページとフィールドコンポーネント
- 関連リストの[オンデマンド読み込み](docs/relations.md#load-related-lists-on-demand)

## クイックスタート

SaaS スターターで作成した Loco アプリでの手順です。

```sh
cargo install --git https://github.com/TOMOSIA-VIETNAM/activeadmin activeadmin-cli

cargo activeadmin install            # アプリに管理画面を追加
cargo activeadmin resource product   # テーブルを管理対象にする
ADMIN_EMAILS=you@example.com cargo loco start
```

`/admin` を開き、設定したメールアドレスでサインインします。アカウントがまだない場合は次のように登録します。

```sh
curl localhost:5150/api/auth/register -H 'Content-Type: application/json' \
  -d '{"name":"You","email":"you@example.com","password":"change-me"}'
```

一覧では[カラムごとの検索](docs/search-and-filters.md#search-individual-columns)も使えます。

`resource` コマンドは `src/models/_entities/` のモデルを読み取り、カラムの型から各フィールドを推測して `src/admin/<table>.rs` を生成します。ラベルやオプションを変えたいときはこのファイルを編集してください。`category_id` をドロップダウンにしたい場合は、先に `category` を追加します。パスワードやトークンなど秘密情報に見えるカラムは除外されます。

CLI を使わずに追加する場合は、[手動でセットアップする](docs/getting-started.md#set-it-up-by-hand)を参照してください。

リソースには説明文を表示したり、[公開ページへのリンク](docs/resources.md#resource-descriptions-and-public-pages)を付けたりできます。

アクションの雛形は `cargo activeadmin action publish --resource products` で生成できます。CLI はフィルター、スコープ、カード、ダッシュボードのグループ、ページも生成します。登録方法の例は [CLI ジェネレーター](docs/generators.md)を参照してください。

## ドキュメント

[レコード見出しの詳細](docs/resources.md#record-heading-details)に、ID、タイムスタンプ、リンクを表示できます。

コーディングエージェントには <https://activeadmin.netlify.app/llms.txt> を読ませてください。使い方と、作業ごとに読むページが書かれています。[activeadmin-resource スキル](skills/activeadmin-resource/SKILL.md)もあります。スキルのフォルダをエージェントの skills ディレクトリにコピーすると、Loco アプリで使えます。`assets/` フォルダは指示ファイルと一緒に置いてください。

| ページ | 内容 |
|---|---|
| [Getting started](docs/getting-started.md) | 管理画面の導入と最初のリソースの定義 |
| [Resources](docs/resources.md) | タイトル、並び順、レイアウト、メニュー、[エディタへのリンク](docs/resources.md#open-the-resource-in-your-editor) |
| [Fields](docs/fields.md) | フィールドの種類、共通オプション、表示、並べ替え、自動検出 |
| [Choices](docs/choice-fields.md) | セレクト、ラジオボタン、チェックボックス、国、状態、タグ |
| [Values](docs/value-fields.md) | 数値、金額、日時、テキスト、構造化データ、画像、位置 |
| [Repeaters and blocks](docs/repeaters-and-blocks.md) | 1 つのレコード内の項目リスト |
| [Rules and validation](docs/field-rules.md) | バリデーション、連動するフィールド、計算値 |
| [Relations](docs/relations.md) | `belongs_to`、ネストしたフォーム、多対多、[関連の権限](docs/relations.md#association-permissions) |
| [Files and rich text](docs/files-and-rich-text.md) | アップロードと上限、書式付きテキスト、画像 |
| [Lists and search](docs/lists.md) | 検索、フィルター、スコープ、グリッド、地図、[行の色](docs/lists.md#row-colors)、[プレビュー](docs/lists.md#record-previews)、[手動の並べ替え](docs/lists.md#manual-record-ordering)、エクスポート |
| [Forms](docs/forms.md) | 保存、保存の確認、複製、初期値、編集の競合 |
| [Actions and bulk changes](docs/actions.md) | [アクションのアイコンとグループ](docs/actions.md#action-icons-and-groups)、[フィードバック](docs/actions.md#action-feedback)、バックグラウンドジョブ、一括変更 |
| [Hooks, trash and history](docs/records.md) | 変更前後のフック、削除前の依存チェック、削除の取り消し、操作履歴 |
| [Realtime updates](docs/realtime.md) | 他の人がレコードを変更すると、開いている一覧・詳細ページ・編集フォームに再読み込みなしで通知 |
| [Permissions](docs/permissions.md) | アクセス制御、[データベースで管理するロール](docs/permissions.md#roles-in-the-database)、[2 段階認証](docs/permissions.md#two-step-sign-in)、[他のユーザーとしてのサインイン](docs/permissions.md#signing-in-as-someone-else)、[レコード ID の秘匿](docs/permissions.md#hidden-record-ids)、レコード・フィールドの可視範囲 |
| [Your own UI](docs/customization.md) | [カードレイアウト](docs/dashboard.md#card-layout)、カスタムページ、[メニュー](docs/customization.md#menu)、フィールドコンポーネント、[カスタムスタイル](docs/customization.md#custom-styles)、[厳格な CSP](docs/customization.md#a-strict-content-security-policy) |
| [Languages](docs/languages.md) | ラベル、メッセージ、リソースごとの保存・削除通知の翻訳 |

[フォームガイド](docs/forms.md#after-saving)では、保存後の遷移先や連続作成について説明しています。

Loco アプリを動くパネルにするまでの手順は [はじめに](docs/getting-started.md) を参照してください。

## アクションのテスト

アプリの dev-dependency で ActiveAdmin の `testing` feature を有効にします。Loco のテストコンテキスト、設定済みのパネル、product のフィクスチャがあれば、次のように書けます。

```rust
use activeadmin::testing::{ActionRequest, Client};

let admin = Client::mount(active_admin, &ctx)?.as_user("admin-pid");
let (status, result) = admin.action("products", "publish", ActionRequest {
    ids: &[product_id.into()],
    ..ActionRequest::default()
}).await?;
assert!(status.is_success(), "{result}");
```

一覧や作成のリクエスト、アクションの入力、認証の設定については [Testing the panel](docs/testing.md) を参照してください。

## 開発

```sh
cargo test
```

`activeadmin-ui/frontend/dist` はコミットされ、クレートに埋め込まれていますが、プルリクエストでは変更しません。マージ後に CI がビルドします。画面を開発するときは、アプリをポート 5150 で起動し、`activeadmin-ui/frontend` ディレクトリで `npm install && npm run dev` を実行してください。

## ライセンス

Copyright (c) 2026 tungnt1203.

[MIT ライセンス](LICENSE)で提供されています。

特に明示しない限り、本プロジェクトに取り込む目的で提出されたコントリビューションは、追加の条件なしに同じライセンスで提供されたものとみなされます。
