# Drives and properties

## Drives

The sidebar lists drives with their free space.

- **Click** a drive that is not mounted to open it.
- **Encrypted drives** ask for their passphrase. Onyx does not keep it.
- **Eject** with the button beside the drive **before you unplug it**. Films playing from it are closed first. If another program still uses the drive, Onyx says so and never forces it.

![Asking for the passphrase of a drive](../images/unlock-dark.png)

Ejecting was not yet tried with a real USB stick. If in doubt, use the tool of your desktop.

## Disk usage

What fills the drive? Press the pie at the bottom of the sidebar, or `Ctrl+Alt+U`. A tab lists your home folder and all mounted drives. Click one to analyse it. You can stop at any time.

![What takes the room in a folder](../images/disk-usage-dark.png)

- **The list** has the largest first. Open folders with the arrow in front, or with `→`.
- **The chart** shows the folder that you have chosen, as **Rings** or as a **Treemap**. Click a part to go into it, and the middle of the rings or the arrow above the chart to go back out.
- **Open folder** or a double click leads to the files. Nothing is deleted from this page.
- **Analyse again** with `F5`. The result is from the moment it was made and does not follow changes.

Sizes are the room that files take on the drive, which can be less or more than their length. Files below 1 MB are added up as "smaller files". Folders on other drives are left out. If Onyx may not read some places, the page says so, and more is in use than it shows.

## Properties

`Alt+Enter`, or "Properties" in the menu. It works for one file or many. The same pages are in the [sidebar](05-previews.md#beside-the-files).

| Page | Has |
| --- | --- |
| General | kind, size, dates, place. For folders, all that is inside is added up |
| Permissions | who may read, change and run it |
| Checksums | see below |
| Details | camera and size of pictures, tags of songs, pages of PDFs, words of texts |

### Permissions

Use the switches, or type a number such as `644`. For a folder you can change everything inside at once, with separate rules for files and folders. A line in a switch means "leave as it is". `Ctrl+Z` takes it back.

### Checksums

![Checksums of a file](../images/properties-checksums.png)

A checksum tells whether two files are exactly the same. To check a download, copy the SHA-256 from its website and paste it into the field. Onyx says whether it fits.

This is also the way to be sure that an important file arrived whole on another drive.

### The usual app

In the properties you can choose which app opens this kind of file from now on. Onyx is one of the choices. This changes it for your whole desktop, not only here.
