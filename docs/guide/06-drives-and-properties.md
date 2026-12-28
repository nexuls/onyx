# Drives and properties

## Drives

The sidebar lists drives with their free space.

- **Click** a drive that is not mounted to open it.
- **Encrypted drives** ask for their passphrase. Onyx does not keep it.
- **Eject** with the button beside the drive **before you unplug it**. Films playing from it are closed first. If another program still uses the drive, Onyx says so and never forces it.

![Asking for the passphrase of a drive](../images/unlock-dark.png)

Ejecting was not yet tried with a real USB stick. If in doubt, use the tool of your desktop.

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
