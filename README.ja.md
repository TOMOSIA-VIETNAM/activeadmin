# stationmaster

[English](README.md) | **日本語**

[Loco](https://loco.rs) 向けの宣言的な管理画面ライブラリです。Rails の Avo の思想に倣っています。テーブルを Rust で記述するだけで、フロントエンドを書かずに `/admin` に管理画面が用意されます。

![指標カードとグラフを並べたダッシュボード](docs/images/dashboard.jpg)

| 一覧 | レコード |
|---|---|
| ![タブ、検索、フィルター、列の集計を備えた商品一覧](docs/images/list.jpg) | ![セクションとサイドパネルを備えた商品のレコードページ](docs/images/record.jpg) |

> スクリーンショットは英語表示です。詳細なドキュメント(`docs/`)は現在英語のみで、リンク先は英語のページになります。

## クイックスタート

SaaS スターターで作成した Loco アプリでの手順です。

```sh
cargo install --git https://github.com/tungnt1203/stationmaster stationmaster-cli

cargo stationmaster install            # アプリに管理画面を追加
cargo stationmaster resource product   # テーブルを管理対象にする
ADMIN_EMAILS=you@example.com cargo loco start
```

`/admin` を開き、設定したメールアドレスでサインインします。アカウントがまだない場合は次のように登録します。

```sh
curl localhost:5150/api/auth/register -H 'Content-Type: application/json' \
  -d '{"name":"You","email":"you@example.com","password":"change-me"}'
```

`resource` コマンドは `src/models/_entities/` のモデルを読み取り、カラムの型から各フィールドを推測して `src/admin/<table>.rs` を生成します。ラベルやオプションを変えたいときはこのファイルを編集してください。`category_id` をドロップダウンにしたい場合は、先に `category` を追加します。パスワードやトークンなど秘密情報に見えるカラムは除外されます。

CLI を使わずに追加する場合は、[手動でセットアップする](docs/getting-started.md#set-it-up-by-hand)を参照してください。CLI はアクション、フィルター、スコープ、カード、ダッシュボードのグループ、ページも生成できます(例: `cargo stationmaster action publish --resource products`)。登録方法の例は [CLI ジェネレーター](docs/generators.md)を参照してください。

## できること

**一覧**
- 検索([関連レコードの名前](docs/lists.md#search-everything)や[カラムごと](docs/lists.md#search-individual-columns)の検索を含む)、フィルター、[ユーザーが追加する条件](docs/lists.md#conditions-a-person-adds)、スコープ、並べ替え、自動更新、その場での編集
- [列の集計](docs/lists.md#column-summaries)、[値の分布](docs/lists.md#column-distributions)、CSV / XLSX / JSON への[エクスポート](docs/lists.md#export)
- テーブル、カード、グリッド、地図のレイアウト、[行の色](docs/lists.md#row-colors)、[レコードのプレビュー](docs/lists.md#record-previews)、[手動の並べ替え](docs/lists.md#manual-record-ordering)

**フォームとフィールド**
- バリデーション、[null として保存](docs/fields.md#saving-empty-values-as-null)、[ヒントと自動入力](docs/fields.md#field-hints-and-autofill)、[リアクティブフィールド](docs/fields.md#reacting-to-another-field)、ファイルアップロード、リッチテキスト
- 豊富なフィールド型: 日付、enum、[配列](docs/fields.md#arrays)、[GeoJSON のエリア](docs/fields.md#areas)、[地図上の位置情報](docs/fields.md#locations)、[国](docs/fields.md#countries)、[アバター](docs/fields.md#avatars)、[外部画像](docs/fields.md#external-images)、[星評価](docs/fields.md#star-ratings)など
- SeaORM のカラム情報からの[フィールド自動検出](docs/fields.md#discovering-fields)、データベース側で行う[計算値・関連値による並べ替え](docs/fields.md#sorting-by-computed-and-related-values)、[値のコピー](docs/fields.md#copying-a-field-value)

**リレーション**
- `belongs_to`、[ポリモーフィック参照](docs/relations.md#polymorphic-belongs-to)、[has-one パネル](docs/relations.md#has-one)、ネストしたフォーム、多対多テーブル
- フォームからの関連レコードの[クイック作成](docs/relations.md#quick-creation)、関連リストの[オンデマンド読み込み](docs/relations.md#load-related-lists-on-demand)

**アクションとレコード**
- カスタムアクション、複数レコードの一括変更・削除、ゴミ箱、変更履歴
- ID、タイムスタンプ、リンクを表示する[レコード見出しの詳細](docs/resources.md#record-heading-details)、レコードやカスタムページのパンくずリスト

**権限**
- リソース・レコード・行・フィールド単位で管理でき、[データベースで管理するロール](docs/permissions.md#roles-in-the-database)や[2 段階認証](docs/permissions.md#two-step-sign-in)にも対応

**ダッシュボード**
- 期間比較付きの指標、折れ線・面・縦棒・積み上げ・円・ドーナツグラフ、テーブル、リスト
- [更新間隔とキャッシュの設定](docs/customization.md#refresh-and-cache-dashboard-cards)、[複数のダッシュボード](docs/customization.md#more-than-one-dashboard)、[最近の操作](docs/customization.md#my-recent-actions)、[リソースページ上のカード](docs/customization.md#cards-on-resource-pages)

**カスタマイズ**
- 任意の言語で書けるカスタムページとフィールドコンポーネント、リソースページ周辺の[スロット](docs/customization.md#slots)、[カスタムスタイル](docs/customization.md#custom-styles)、[リソースの説明と公開ページへのリンク](docs/resources.md#resource-descriptions-and-public-pages)
- 管理者向けの[設定状況ページ](docs/customization.md#configuration-status)と、ラベル・メッセージの翻訳

## ドキュメント

| ページ | 内容 |
|---|---|
| [Getting started](docs/getting-started.md) | 管理画面の導入と最初のリソースの定義 |
| [Resources](docs/resources.md) | タイトル、並び順、レイアウト、メニュー、[エディタへのリンク](docs/resources.md#open-the-resource-in-your-editor) |
| [Fields](docs/fields.md) | フィールドの種類、オプション、バリデーション、計算値 |
| [Relations](docs/relations.md) | `belongs_to`、ネストしたフォーム、多対多、[関連の権限](docs/relations.md#association-permissions) |
| [Files and rich text](docs/files-and-rich-text.md) | アップロードと上限、書式付きテキスト、画像 |
| [Lists and search](docs/lists.md) | 検索、フィルター、スコープ、グリッド、地図、カスタムレイアウト、エクスポート |
| [Forms](docs/forms.md) | 保存、[保存後の遷移先](docs/forms.md#after-saving)、複製、初期値、編集の競合 |
| [Actions and bulk changes](docs/actions.md) | [アクションのアイコンとグループ](docs/actions.md#action-icons-and-groups)、[フィードバック](docs/actions.md#action-feedback)、バックグラウンドジョブ、一括変更 |
| [Hooks, trash and history](docs/records.md) | 変更前後のフック、削除前の依存チェック、削除の取り消し、操作履歴 |
| [Permissions](docs/permissions.md) | アクセス制御、レコード・フィールドの可視範囲 |
| [Your own UI](docs/customization.md) | ダッシュボード、[カードレイアウト](docs/customization.md#card-layout)、カスタムページ、[メニュー](docs/customization.md#menu)、フィールドコンポーネント、[厳格な CSP](docs/customization.md#a-strict-content-security-policy) |
| [Languages](docs/languages.md) | ラベル、メッセージ、リソースごとの保存・削除通知の翻訳 |
| [Testing the panel](docs/testing.md) | アクション、一覧、作成リクエストのテストと認証の設定 |

コーディングエージェント向けには、[API マップ](llms.txt)と [stationmaster-resource スキル](skills/stationmaster-resource/SKILL.md)があります。スキルのフォルダをエージェントの skills ディレクトリにコピーすると、Loco アプリで使えます。`assets/` フォルダは指示ファイルと一緒に置いてください。

## アクションのテスト

アプリの dev-dependency で Stationmaster の `testing` feature を有効にします。Loco のテストコンテキスト、設定済みのパネル、product のフィクスチャがあれば、次のように書けます。

```rust
use stationmaster::testing::{ActionRequest, Client};

let admin = Client::mount(station, &ctx)?.as_user("admin-pid");
let (status, result) = admin.action("products", "publish", ActionRequest {
    ids: &[product_id.into()],
    ..ActionRequest::default()
}).await?;
assert!(status.is_success(), "{result}");
```

## 開発

```sh
cargo test
```

`frontend/dist` はコミットされ、クレートに埋め込まれていますが、プルリクエストでは変更しません。マージ後に CI がビルドします。画面を開発するときは、アプリをポート 5150 で起動し、`frontend` ディレクトリで `npm install && npm run dev` を実行してください。

## ライセンス

Copyright (c) 2026 tungnt1203.

[MIT ライセンス](LICENSE-MIT)または [Apache License 2.0](LICENSE-APACHE)のいずれかを選択して利用できます。

特に明示しない限り、本プロジェクトに取り込む目的で提出されたコントリビューションは、追加の条件なしに同じライセンスで提供されたものとみなされます。
