# Setup Assistant

The **Setup Assistant** helps you choose the apps for a fresh system, one
category at a time. At the end, everything is installed at once.

Open it from the sidebar or from **Next Steps** on [Home](home.md).

![One step of the Setup Assistant with its apps and one picked](images/setup-step.png)

## Pick your apps

1. Click **Next** on the first page.
2. Click **Install** on every app you want. **Unqueue** drops the choice again.
3. Click **Next** to go to the next category. You can skip a category by
   choosing nothing.

To jump to a category, open the list between **Back** and **Next**. Your choices
are kept.

If an app is already installed, its button says **Remove**. The app is then
removed when you apply.

> [!NOTE]
> Nothing is installed while you choose. You can leave the assistant at any time
> and continue later.

## Check the summary and apply

1. The **Summary** lists what will be installed, removed and enabled. Click
   **Review and Apply**.
2. Check the list and click **Apply**.
3. Enter your password.

If everything worked, the assistant shows **Done**. Click **Restart…** to
restart the computer, or **Finish Setup** to go to Home.

If a step fails, the assistant stays open and the changes that are left stay in
the queue. See [If a step fails](applying.md#if-a-step-fails).

## What comes along with an app

Some apps need more than one package to work:

- [Docker](https://wiki.archlinux.org/title/Docker),
  [Podman](https://wiki.archlinux.org/title/Podman),
  [Cockpit](https://wiki.archlinux.org/title/Cockpit) and the virtual machine
  managers also turn on their system service.
- [Kernels](kernels.md) come with their headers, which drivers such as NVIDIA
  need.
- [Fcitx5](https://wiki.archlinux.org/title/Fcitx5) input methods come with
  their settings program.

[LibreOffice](https://wiki.archlinux.org/title/LibreOffice) exists as
**LibreOffice Fresh** with the newest features and **LibreOffice Still** with
fewer changes. Only one of them can be installed, so choosing one drops the
other.

## Use the keyboard

| Key         | What it does                       |
| ----------- | ---------------------------------- |
| `Alt+Right` | Goes to the next step              |
| `Alt+Left`  | Goes back                          |
| `Tab`       | Moves between the rows and buttons |
| `Space`     | Installs or drops the selected app |

## If an app or a step is missing

The assistant only shows apps that your system can install. See [Why some apps
are missing](discover.md#why-some-apps-are-missing).

## See also

- [App Catalog](discover.md)
- [Gaming](gaming.md)
- [Review and apply changes](applying.md)
- [List of applications](https://wiki.archlinux.org/title/List_of_applications)
  in the ArchWiki
