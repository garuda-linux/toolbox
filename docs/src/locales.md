# Languages

**Languages** sets the language of your system and installs the translations of
your programs.

![The Languages page with its locale list](images/locales.png)

A [locale](https://wiki.archlinux.org/title/Locale) is a language together with
a country, for example `de_DE.UTF-8` for German in Germany. It also sets how
dates, numbers and currencies look.

## Change the system language

1. Find your language in the list and click **Enable**, if it does not say
   **Enabled** already.
2. Choose it under **System language**.
3. Open the **Language Packs** tab and click **Queue All Missing** to get the
   translations of your programs.
4. [Apply your changes](applying.md).
5. Log out and in again.

> [!NOTE]
> The language of Garuda Toolbox itself can be changed separately in
> [Settings](settings.md#change-the-language).

## Find a locale

Type a language, a country or a code in the search field, for example `german`
or `de_`.

- **UTF-8 Only** hides old character sets. Leave it on unless an old program
  needs one.
- **Enabled Only** shows the locales that are turned on.

## Turn off a locale

Click **Disable** and [apply your changes](applying.md). The locale of the
system language, the last enabled locale and locales that are used for dates or
numbers cannot be turned off. A message says which setting uses them.

## Install language packs

Some programs, such as Firefox and LibreOffice, have their translations in
separate packages. The **Language Packs** tab lists the packs for your enabled
locales and your installed programs.

![The Language Packs tab with two packs that are not installed](images/locales-packs.png)

- **Install** or **Remove** changes one pack.
- **Queue All Missing** adds every pack that is not installed.

Then [apply your changes](applying.md).

## If a list stays empty

| Message                                      | What to do                                                   |
| -------------------------------------------- | ------------------------------------------------------------ |
| **No locale matches**                        | Click **Clear Search**.                                      |
| **No locale under … matches …**              | Click **Show All N Matches** to turn off the filters.        |
| **No language packs found**                  | Nothing. No installed program has a pack for your languages. |
| **Locales are not available on this system** | This page does not work on this system.                      |

## See also

- [System Tweaks](system-settings.md)
- [Settings and About](settings.md)
- In the ArchWiki: [Locale](https://wiki.archlinux.org/title/Locale), [Input
  method](https://wiki.archlinux.org/title/Input_method) for typing Chinese,
  Japanese or Korean
