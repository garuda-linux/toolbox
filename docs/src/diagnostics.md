# Diagnostics

**Diagnostics** collects information about your system that helps others to find
a problem, for example in the [Garuda Linux
forum](https://forum.garudalinux.org/).

![The Diagnostics page with a collected report](images/diagnostics-report.png)

Collecting a report changes nothing, and nothing leaves your computer until you
share the report.

## Collect a report

Click **Collect** beside a report:

| Report                 | Use it for                                                                                       |
| ---------------------- | ------------------------------------------------------------------------------------------------ |
| **System information** | Every question in the forum. It lists your hardware and drivers.                                 |
| **System health**      | Common problems that Garuda knows about                                                          |
| **Boot time**          | A computer that starts slowly                                                                    |
| **Journal**            | Programs and services that fail, see [Journal](https://wiki.archlinux.org/title/Systemd/Journal) |
| **pacman log**         | An update or installation that went wrong                                                        |
| **Kernel log**         | Hardware that does not work                                                                      |
| **Full report**        | Everything above in one report                                                                   |

**Journal** and **Kernel log** may ask for your password. Type in **Search the
report** to only see the lines with a certain word.

If a report could not be collected, the page says why. **System information**
and **System health** are only available on Garuda Linux.

## Share a report

1. Click **Share Report…**.
2. Read the text. It is exactly what will be uploaded.
3. Click **Upload**.
4. Click **Copy Link** and paste the link into your post.

![The question before an upload, with the text that goes out](images/diagnostics-upload.png)

> [!WARNING]
> Anyone who has the link can read the report. The report is deleted after one
> month.

The report is encrypted on your computer before it is sent, and the server
cannot read it.

If you prefer to paste the text itself, click **Copy Report** instead. **Copy
Report** does not replace anything.

### What the upload replaces

Details that identify you or your computer are replaced, for example by
`<user>`:

- Your user name, your home folder and the name of the computer, the latter also
  in capital letters
- The serial numbers of the computer
- UUIDs, such as those of partitions, and every ID of 32 hexadecimal digits, such
  as the machine ID
- Hardware (MAC) addresses with colons, dashes or underscores, and in the names
  of network interfaces: `enx`, `wlx`, `wwx` or `ibx` with 12 digits
- Public internet addresses

Some harmless text is replaced with them:

- Every word that equals your user name or the name of the computer. If your
  computer is called `garuda`, `/usr/share/garuda` changes too
- File checksums of 32 digits, and versions of four numbers such as `3.3.41.1`

These stay in the report:

- Your user name in another spelling, such as with a capital letter
- Your user name and the name of the computer directly beside a letter, a digit
  or an underscore
- Your home folder with some of its characters written as `%20` or the like
- The serial numbers of your disks, and disk IDs that are no UUID, such as
  `wwn-…`, `nvme-eui…` with 16 digits or the `1A2B-3C4D` of a FAT partition
- Longer checksums, and internet addresses of your home network
- Public IPv4 addresses inside a longer name, such as `client-8.8.4.4.ovpn`, or
  written backwards in a DNS name that ends in `.in-addr.arpa`

> [!NOTE]
> Other names are not recognized, such as the name of your Wi-Fi network or an
> email address. Use **Search the text** in the dialog to look for them before
> you upload.

### Delete an uploaded report

Choose **Delete Now…** in the **⋮** menu beside the link. To delete the report
later, use **Copy Delete Link** and keep that link to yourself.

> [!NOTE]
> The app does not save the links. If you close it without copying the delete
> link, the report stays online until it expires.

### When the upload fails

| Message                                                                 | What to do                                                                 |
| ----------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| **bin.garudalinux.org could not be reached**                            | Check your internet connection and try again.                              |
| **The paste service refused the report**                                | The report is too large. Share a single report instead of **Full report**. |
| **The paste service sent an answer Garuda Toolbox does not understand** | Try again later.                                                           |

If it still does not work, click **Copy Report** and paste the text into your
post.

## Use the command line

```console
$ garuda-toolbox diagnostics inxi
$ garuda-toolbox diagnostics all --upload
```

See [The command line](cli.md#diagnostics) for the names of the reports.

## See also

- [Troubleshooting](troubleshooting.md)
- [Maintenance](maintenance.md)
- [General
  troubleshooting](https://wiki.archlinux.org/title/General_troubleshooting) in
  the ArchWiki
