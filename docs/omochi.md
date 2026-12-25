# omochi Interface Design Guidelines

## 適用範囲

寸法は表示倍率100%での論理px。ViewKitのThemeから取得し、文字と操作面の最小寸法を
区別する。アプリは用途を指定する。物理ピクセル、画像の原寸、文書の倍率、端末の
文字セル、製品固有の初期ウィンドウサイズを一律にUIの余白へ置換しない。
初期寸法は `WindowOptions::size_profile` と `WindowProfile` で用途を選ぶ。
倍率と文字サイズの範囲、刻み、プリセットは `viewkit::appearance` を参照する。
プリセット名は保存せず、個別値から一致するものを表示する。
以下は採用仕様。個々の実装の対応状況とは区別する。

## 基本規則

- 色は現行omochiの明暗別の意味色を使う。利用者のアクセント指定を尊重する。
  浮いた面は不透明度96%、ぼかしなし。輪郭は本文色12%の1px、接地影は黒3%で
  Y方向1px、ぼかし3px。拡散影なし。ウィンドウ装飾・モーションは現行を維持。
- 入れ子の角は同心にする。内半径は外半径から余白を引き、下限0。
  逆算する場合の余白は外半径と内半径の差。例は外24、余白16、内8。
- 見出し17・ウェイト600、本文15・行高20、ラベル13、補足12。
  omochi標準UI書体のラテン文字と半角数字は日本語の105%。全角文字、絵文字、等幅書体、独自書体は対象外。行高は維持。追加字間0。ラベルは字形の中心で揃える。
  13pxのPlex JPの比較では入力の補正は下へ1.5px。書体変更時の二重補正を避ける。
- Material Symbolsは20、追加線なし、文字との間隔はボタン4、その他8。通常は輪郭、選択は塗りと
  アクセントを併用。塗りがない場合は輪郭を維持。メニューのアイコンは補助文字色。
- 画面外周12、行の上下各8、セクション間16、ラベルと入力の間8。
  ラベルと欄が収まらないときは関連する欄をまとめてラベルの下に置き、左端を揃える。
  長文は折り返し、高さを伸ばす。最小幅でも操作が失われないようスクロールを許す。

## 部品別の規則

| 用途 | 寸法・振る舞い |
|---|---|
| ボタン・入力 | 小ボタンは高さ24・左右余白8、中ボタンは高さ30・左右余白12。角半径9。入力は高さ24、角半径6、左右余白8。輪郭20%。主要操作はアクセント、破壊的操作は危険色の文字。通常・ホバー・押下・フォーカス・無効を区別 |
| 選択 | チェックとラジオ14、チェック半径3、枠52%。スイッチ28×16、行高24。混合選択は横棒 |
| 進捗 | スライダーと同じ6、両端は丸。進捗不定時は割合を読ませない。スライダーとセグメントは現行を維持 |
| タブ | 高さ28、左右18、間隔0。選択面を本文につなげる。左右・Home・Endで移動し、選択中を可視範囲に保つ |
| サイドバー | 幅184、行32、半径8、アイコン間隔10、区切り余白16。選択は面とアイコンで表す |
| ツールバー | 高さ42、小ボタン24・中ボタン30、間隔4、左右10。通常は枠なし。輪郭表示設定を優先 |
| ダイアログ | 幅392、余白18、アイコン36を本文左に置く。操作は独立した下部に均等幅・間隔8。主要操作は右端 |
| 通知 | 右上のステータスバー直下、右・上10、幅300、半径14、アイコン20。バナーを閉じても履歴は残す |
| ヒント・ポップオーバー | 矢印付き。半径は順に8と16、対象から8、ポップオーバー行30。ホバー・フォーカス・長押しで説明、Escで閉じて元に戻す |
| メニュー | 幅202、行28、半径16、内側7。アイコン付き。上下で移動、右で子を開き左で親へ。子が画面外に出るときは配置を反転 |
| 一覧と表 | 行30、左右9、アイコン間隔9、選択半径7。内側に選択面を置き、偶数行は紙色25%＋薄い面75%。選択・ホバーを優先し、並べ替え後も同じ対象を選択 |
| 成功・警告・エラー・情報 | 状態色は20のアイコンだけに使う。余白8、背景なし。状態名と本文を併記 |

## アクセシビリティ

| プリセット | 倍率・文字 | 追加設定 |
|---|---|---|
| A 標準（既定） | 100%・13 | 個別の強調はオフ |
| B 視認性 | 100%・15 | ウィンドウボタン拡大、輪郭常時表示、フォーカス情報、コントラスト強調 |
| C 操作性 | 110%・16 | Bの各設定に加えて動きの軽減、操作域44以上 |

プリセット適用後も各項目を変更できる。表示倍率75〜200%は5%刻み、文字10〜24は1刻み。
タッチでは操作域44以上を確保し、隣同士の領域を重ねない。フォーカス表示と読み上げに
操作名・状態を渡す。動きの軽減時にも結果を静止状態で識別できるようにする。

## ViewKitでの実装


omochiはmochiOSのネイティブUIに共通する造形・状態・動きの規則です。
ViewKitの既存のThemeと部品を実装基盤とし、並行する別のテーマは作りません。
Kinakoの確定仕様とユーザーのデザイン指定を優先します。

## 基礎

色、書体、余白、曲率、線幅は`resources/var`のFigmaエクスポートから生成する
`FigmaTokens`を基準にします。部品は`Theme`の意味別トークンを参照します。
アクセントは`Theme::with_accent`で一貫して反映します。ロゴ、標準アイコン、
Dockなどの個別の確定デザインを、共通部品の更新に便乗して変更しません。

| 用途 | 実装上の基準 |
|---|---|
| ボタン | `theme.button`、`theme.layout` |
| 入力欄 | `theme.text_field`、`theme.typography` |
| メニュー | `theme.menu`、`Menu::compact`、`Menu::group` |
| パネル | `Surface::floating`、`theme.surface` |
| カード | `Card`、`theme.card` |
| 余白・曲率・影 | `theme.spacing`、`theme.radius`、`theme.shadows` |
| 動き | `theme.motion` |

## アイコン付きボタン

テキストとVK Symbolを組み合わせる通常の操作には、
`Button::new("New Message").leading_symbol(SymbolName::Pencil)`を使います。
`ButtonSize`に応じた文字・アイコンの寸法、内側の余白、間隔、配置をButtonで計算し、
文字とアイコンに同じ状態色を適用します。狭い幅ではラベルを1行で省略します。
アプリ側でHStackを組み、ボタンごとの余白・文字サイズを再定義しないでください。
`Button::content()`にも同じButtonSizeの共通左右余白を適用します。
カスタム内容の計測幅と描画幅を同じ余白で縮め、背景・入力領域は維持します。
ListRow・MenuItem・Pickerなど自身の意味別トークンで余白を管理する合成部品や、
矩形全体の座標を使用するセルは`content_padding(false)`で二重適用を避けます。
アプリ側で通常ボタンの左右Paddingを重ねる必要はありません。

## 操作状態

- 通常、ホバー、押下、無効、キーボードフォーカスを区別します。
- ホバーは配置・寸法を動かさず、既存の状態色へ滑らかに遷移します。
- 押下の状態色、無効化、入力エラーは即時反映します。処理の実行を演出の終了まで待たせません。
- ポインターでフォーカスしてもキーボード入力先は維持し、外側のフォーカス枠は表示しません。
- Tabで移動した対象にはフォーカス枠を表示します。入力カーソルと選択表示は操作方法を問わず維持します。
- メニュー項目はButtonと同じ状態遷移を使います。メニュー全体の開閉は共通の表示用トークンを使います。

## 動き

ButtonとTextFieldは同じ色補間処理を使います。途中でホバーを反転した場合は、
その時点で表示されている色から次の状態へ移ります。初回描画は完成状態で表示し、
静止後はアニメーション用の再描画を止めます。

既存の`MotionTokens::DEFAULT`はfast=100ms、standard=180ms、slow=280msです。
これは現在の実装値であり、Kinakoの確定した最終値ではありません。
共通部品の状態色にはfastを使い、新たな数値を部品ごとに持たせません。
動きを抑える場合は`theme.motion = theme.motion.reduced()`を使います。

OSメニューの表示は、iPadの軽快な展開を参考に、左上の起点から92%→100%へ
一様に拡大する動きとフェードを組み合わせます。開くときは`menu`（220ms / ease-out）、
閉じるときは`menu_dismiss`（140ms / ease-in）を使います。過度な弾みは加えません。
これらと`menu_closed_scale`は調整用の提案値で、Kinakoの確定仕様ではありません。

`PaintContext::with_presentation`は配置を確定した子の描画命令だけを変換します。
文字サイズ・行高・クリップも同率で変換し、開閉中のレイアウト変更を避けます。
現在の透明度は要素単位で掛ける方式で、オフスクリーンのグループ合成ではありません。
アクセシビリティの座標はフォーカスを維持するため論理座標のままとし、ポインターは
描画に使った変換で逆変換します。キーボード・セマンティックコマンドの座標は変換しません。
閉じる処理は即時に実行し、残る描画は操作対象・フォーカス範囲から外します。
`VisibilityTransition`を所有側で保持し、途中反転時は直前の曲線で求めた位置から接続します。
終端で再描画を止め、`reduced()`では開閉を即時反映します。

現在の適用先はOSメニューと右上のコントロールセンターです。
コントロールセンターは右上を起点に同じ時間・倍率で展開し、スライダーの操作座標も
逆変換します。詳細画面は閉じる途中も保持し、グリッドへ切り替わることを防ぎます。
詳細を開く／戻るにはstandard（180ms）とspacing.extra_largeの短い横移動を使い、
グリッドと詳細を逆方向のフェードでつなぎます。配置は各画面の完成状態で固定し、
途中反転は同じ進行度から再開します。戻る途中も詳細を描画しますが、操作対象は
移動先だけに限定し、親のフォーカス範囲は切り替え中も維持します。パネル全体の
開閉と画面内の移動が重なる場合は、両方の変換を逆順に適用して入力座標を求めます。
コンテキストメニューへの同じ表示遷移の適用は、まだ行っていません。

Viewの再構築をまたいで操作状態を保持する場合は、アプリが所有する
`ButtonInteractionState`や`TextFieldInteractionState`を共有して渡します。
`Button::with_interaction_and_label`と`TextField::with_interaction`がその入口です。

## 確認用アプリと適用範囲

ViewKit Testに通常・アクセント・危険・無効ボタン、入力欄、エラー・無効入力欄、
メニューを並べています。色やフォントを変えず、ホバーの反転、押下、Tab移動を確認できます。
Buttonを使うメニュー、サイドバー、タブなども共通の状態描画を利用します。

通知センターのパネルには`Surface::floating`、通知には`Card`、グループの展開と
削除には`Button`を使います。開閉には`VisibilityTransition`とstandardの動きを使い、
閉じる途中で開き直しても表示位置を飛ばしません。グループ化とAppCoreからの
基本通知送信は接続済みです。返信・入力・進行状況などの通知内操作と、OS設定からの
動きの抑制は、未接続の機能として扱います。


## 操作面の粘弾性（参照モデルの移植・第1段階）

omochiの核は、操作した位置の周囲がへこみ、引くと輪郭の一部が伸び、力を離すと
保持時間に応じて形が戻る粘弾性です。単純な拡縮や減衰バネの追加とは区別します。

参照はリポジトリルートから`../omochi/playground/omochi.js`と
`../omochi/playground/button/index.html`です。`viewkit::omochi`へ次を移植しています。

- Burgersモデルのクリープコンプライアンスと正規化したクリープ量。
- 弾性・遅延弾性・粘性を保持時間に応じて混合した回復エンベロープ。
- 押した位置を基準にした局所的なへこみ、粘性を伴う追従、中心固定、先端の伸びと首の収縮。
- 部品ごとのMaterialと共通の物理計算。Buttonは参照のBUTTON素材を使います。

設定は`theme.motion.omochi`に集約しています。Nativeのイベント時刻を使い、短いクリックも
取りこぼさず、クリックの実行を回復アニメーションの終了まで待たせません。
キーボードは中央を押し位置として、キーを離すと回復します。文字・配置・クリック範囲と
アクセシビリティ座標は固定です。無効化・`reduced()`では変形を解除します。

描画には`DrawCommand::DrawContour`を使います。元の点列を0.68のtensionで平滑化し、
曲線の誤差に応じて頂点数を決めます。重複した閉点は平滑化前に取り除きます。
GPUは三角形と1物理pxのAA帯、CPUは同じ輪郭のパスを描画します。
角の押下で輪郭が折り返しても、非ゼロ巻き数規則で面を塗ります。
毎フレームSVGを再生成・画像化せず、画像アトラスを消費しません。
静止・回復完了後は再描画を止めます。

適用先はStandard・Primary・Accent・Dangerの独立したボタンです。
Ghost・Custom、Dock・システムバー・メニューなどに埋め込まれた操作は今回の対象外です。
`Button::omochi(false)`で比較用に無効化できます。
入力欄は参照のtext-fieldと同様に安定した面を保ちます。先に試した一様圧縮と
「ボタンの45%」という独自設定は取り除いています。

| 寸法 | 初期値と根拠 |
|---|---|
| 標準ボタンの高さ | 24px |
| 標準ボタンの角半径 | 6px |
| 標準ボタンの文字 | 13px（参照。フォントファミリーは既存テーマ） |
| 小／大の高さ | 24／32px（既存Spacingに基づく調整案） |
| 標準の左右余白 | 10px |
| 自動幅の下限 | 64px（既存Spacingに基づく調整案。明示幅を優先） |

標準寸法は `theme.controls` と `theme.button` から取得します。
ViewKit Testに3サイズと、動きあり／なしの比較欄を設けています。

Nodeで元のJavaScriptを評価した数値をテストへ保存し、クリープ・回復・局所変形の
一致を確認します。描画・入力・プロセス間転送についても別に検証します。

## 動く操作面（第2段階）

Switch・標準の横Slider・SegmentedControlへ、各playgroundの駆動と素材を適用しています。
Buttonの押し込みを全てに流用するのではなく、動く部位と力の入力を分けます。

| 部品 | 参照する入力と反応 |
|---|---|
| Switch | `switch/index.html`の指数追従、移動速度に応じた方向別の伸び（前72%・後28%）、首の収縮、押下の膨らみ |
| Slider | `slider/index.html`の速度入力（移動と逆向き・縦成分12%）、静止時の速度減衰、Burgers素材の回復、押下時の連続した最大20%拡大 |
| SegmentedControl | `segmented-control/index.html`の選択面の追従、進行方向の端を引く駆動、同じBurgers素材での変形・回復 |

素材は`Material::SLIDER`・`Material::SELECTION`へ集約しています。参照の形状を描画画像として
持ち込まず、既存テーマの部品寸法へ合わせた論理座標の輪郭を生成します。Switchの輪郭も
共通の曲線平滑化を使うため、参照のSVG点列との画素単位の一致は保証しません。
色・フォント・通常時の寸法・ラベル位置・ヒット領域は各部品の既存テーマを使います。

`SwitchInteractionState`、`SliderInteractionState`、`SegmentedControlInteractionState`を所有し、
`with_interaction(binding, state)`へ渡すことで、Viewの再構築や途中反転でも同じ操作面を保ちます。
Settingsは設定項目ごとにこれらを保持し、ViewKit Testにも実際に操作できる比較欄があります。
単に`new(binding)`を使う場合は、再構築時にBindingの遷移からSwitch・選択面の移動を再開できますが、
部品固有の変形履歴は新しくなるため、連続した操作には共有状態を推奨します。

Switchのドラッグ値はリリース時に確定し、描画中やアニメーション完了時に設定を書き換えません。
Sliderの既存の値域・刻み・ドラッグ終了時のcommit、選択部品の無効項目・キーボード操作は維持します。
変形は`DrawContour`で描き、静止時は通常の矩形描画へ戻ります。動きが収まれば再描画を停止し、
`theme.motion.reduced()`と無効化では変形を解除して確定位置を表示します。

今回の適用範囲に縦型のレベルSlider・Tabs・Stepper・スクロールバーは含みません。
入力欄は参照と同じく、文字入力を安定させる面として保ちます。

## Layout and raster consistency

`StackAlignment::FirstBaseline` aligns mixed text sizes through the shared
`View::first_baseline` measurement hook. `Text`, input fields, field labels,
stack containers, padding, identified views, and boxed/shared views propagate
this metric. Non-text content falls back to its bottom edge. Existing centered
stacks retain their behavior; use baseline alignment for label/value lines.

`ListRow::density(RowDensity::{Compact, Regular, Touch})` selects common row
metrics. The omochi desktop minimum is 30px, compact rows use 24px and touch rows use 64px. These are minimums; wrapped text,
subtitles, and larger accessibility text continue to grow. Sidebar selections
use the same semantic corner radius as other row controls.

All these dimensions are logical pixels. `renderer::PixelGrid` supplies the
shared physical-pixel rounding rule and a one-physical-pixel hairline width.
Text origins/baselines snap consistently; shaped glyph advances retain their
subpixel positions. Fractional rectangular fills use area coverage rather than
relying on the backend's MSAA setting.

Raster colors use **premultiplied encoded RGBA8 / UNORM source-over**, including
coverage masks. This is the current compatibility contract, not linear-light or
color-managed rendering. Do not enable sRGB decoding for an atlas alone while
leaving theme vertex colors encoded. `Color::relative_luminance` and contrast
helpers linearize sRGB only to evaluate contrast, not to change surface blending.

`ImageSampling::Bicubic` prepares Catmull–Rom filtered pixels for the physical
destination size, followed by bilinear placement. Negative filter lobes are
clamped to preserve premultiplied alpha. Prepared images use an LRU cache with
32 entries and a 64MiB retained-source-plus-output budget; individual outputs
are capped at 32MiB. Large CPU draws retain a direct cubic fallback. GPU image
requests beyond that preparation budget fail explicitly rather than silently
substituting another filter. Linux has a separate nearest sampler. The native
linear atlas handles nearest images at integral physical bounds after 1:1
preparation; fractional nearest placement selects the correct CPU path.

The shared convex coverage code caches full-coverage and disjoint edge regions
in local coordinates. Translation reuses them, while size, radius, or DPI
changes invalidate them. Framework/compositor caches are bounded to 64 shapes
and 4MiB each. CPU corner masks also remain bounded. Native compositor borders
use fractional physical widths and cached normal-offset corner masks.

For renderer comparisons, set `VIEWKIT_RENDERER_DIAGNOSTICS=1` on Linux and
inspect ViewKit startup/fallback logs on mochiOS. Compare logical/physical size,
scale, atlas limits, image resources, MSAA, and the blend contract. Native
1024×512 atlas limits and the host's external image textures still differ;
large native images can use the full-quality CPU renderer. Software tests do
not replace a display-level check of small text, thin borders, wallpaper
contrast, and shadow banding.
