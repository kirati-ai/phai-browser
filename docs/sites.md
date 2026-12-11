# Sites Thai people use: tried in Phai Browser

What บ1 is measured by (blueprint phai-os 2.8): at least half open well; the rest go to Firefox
in one click. Each row: what happened, and when.

| Site | What | 2026-12-04, servoshell (Servo main, Windows, release) |
|---|---|---|
| phai-erp.monrak.net | Phai ERP | opens, drawn right (shots/phai-erp.png) |
| www.thairath.co.th | news | opens, Thai drawn with its marks; a large headline breaks inside a word (บ2); Google Tag Manager script error |
| pantip.com | forum | opens, drawn right (Thai menus, icons) |
| www.sanook.com | portal | no picture in 45 s (2 script errors): to Firefox |
| www.gov.go.th / www.rd.go.th | government, tax | rd.go.th opens (its mourning page, Thai right); gov.go.th: "client error (Connect)" |
| www.youtube.com | video | only the search bar; videos not drawn (12 script errors): to Firefox |
| shopee.co.th / www.lazada.co.th | shopping | Lazada opens (banners, Thai); Shopee a white page: to Firefox |
| line.me | chat | opens, drawn right |
| www.kasikornbank.com / www.scb.co.th | banks | kasikornbank.com opens (its mourning page) |
| th.wikipedia.org | encyclopedia | opens, Thai text and layout right |

**2026-12-04 count:** 8 of 12 open well (Phai ERP, Thairath, Pantip, rd.go.th, LINE, Kasikorn, Thai
Wikipedia, Lazada): more than half, as บ1 asks. Not yet: YouTube, Shopee, gov.go.th, Sanook (the
shell sends these to Firefox in one click). The pictures stay out of git (the sites' own content).

## 2026-12-11: Phai Browser 0.1.3 (Servo with Phai's patches, Windows, release)

The four that did not open on 2026-12-04, tried again in Phai Browser's own window (`--window`, 30-40 s, a fresh
profile, not signed in):

| Site | 2026-12-11 |
|---|---|
| www.youtube.com | **the home page and search open, drawn right** (Thai menus, thumbnails, the filter chips). **Videos play** since MSE (docs/mse.md, the same day): VP9 + Opus with sound and YouTube's captions, seeking, the quality changed while playing (480p to 720p60), a 10-minute video played whole, the next video started by YouTube. A video's title with an emoji shows boxes in the tab (the tab's font) |
| shopee.co.th | sent to its own `verify/traffic/error` page (choose a language): Shopee's traffic check does not take this browser as a person's. Its script probes Firefox's automation (`chrome://juggler/...` in a worker) since Servo says it is Firefox (`rv:153.0 Servo/... Firefox/153.0`). Not a page drawn wrong: what its check wants is Shopee's |
| www.sanook.com | **opens**: menus, headlines and pictures in Thai, drawn right (one large picture left empty) |
| www.gov.go.th | the name does not resolve at all today (curl: "Could not resolve host"): the site's, not the browser's |

**2026-12-11 count:** 10 of 12 open (Sanook and YouTube's pages added); YouTube's videos play (MSE); Shopee's check
and gov.go.th's name are on their side.
