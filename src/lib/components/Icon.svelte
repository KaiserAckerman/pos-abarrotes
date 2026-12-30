<script lang="ts" module>
  // Íconos Phosphor (peso regular) incluidos en la app como SVG (licencia MIT).
  // Para agregar uno: importa su archivo con ?raw y súmalo al mapa.
  import shoppingCart from "@phosphor-icons/core/assets/regular/shopping-cart.svg?raw";
  import packageIcon from "@phosphor-icons/core/assets/regular/package.svg?raw";
  import printer from "@phosphor-icons/core/assets/regular/printer.svg?raw";
  import chartBar from "@phosphor-icons/core/assets/regular/chart-bar.svg?raw";
  import gear from "@phosphor-icons/core/assets/regular/gear.svg?raw";
  import barcode from "@phosphor-icons/core/assets/regular/barcode.svg?raw";
  import warning from "@phosphor-icons/core/assets/regular/warning.svg?raw";
  import checkCircle from "@phosphor-icons/core/assets/regular/check-circle.svg?raw";
  import database from "@phosphor-icons/core/assets/regular/database.svg?raw";
  import plus from "@phosphor-icons/core/assets/regular/plus.svg?raw";
  import minus from "@phosphor-icons/core/assets/regular/minus.svg?raw";
  import trash from "@phosphor-icons/core/assets/regular/trash.svg?raw";
  import magnifyingGlass from "@phosphor-icons/core/assets/regular/magnifying-glass.svg?raw";
  import x from "@phosphor-icons/core/assets/regular/x.svg?raw";
  import arrowCounterClockwise from "@phosphor-icons/core/assets/regular/arrow-counter-clockwise.svg?raw";
  import flask from "@phosphor-icons/core/assets/regular/flask.svg?raw";
  import money from "@phosphor-icons/core/assets/regular/money.svg?raw";
  import xCircle from "@phosphor-icons/core/assets/regular/x-circle.svg?raw";
  import backspace from "@phosphor-icons/core/assets/regular/backspace.svg?raw";
  import arrowLeft from "@phosphor-icons/core/assets/regular/arrow-left.svg?raw";
  import check from "@phosphor-icons/core/assets/regular/check.svg?raw";
  import info from "@phosphor-icons/core/assets/regular/info.svg?raw";
  import cashRegister from "@phosphor-icons/core/assets/regular/cash-register.svg?raw";
  import pencilSimple from "@phosphor-icons/core/assets/regular/pencil-simple.svg?raw";
  import floppyDisk from "@phosphor-icons/core/assets/regular/floppy-disk.svg?raw";
  import receipt from "@phosphor-icons/core/assets/regular/receipt.svg?raw";
  import truck from "@phosphor-icons/core/assets/regular/truck.svg?raw";
  import listChecks from "@phosphor-icons/core/assets/regular/list-checks.svg?raw";
  import clockCounterClockwise from "@phosphor-icons/core/assets/regular/clock-counter-clockwise.svg?raw";
  import arrowCircleDown from "@phosphor-icons/core/assets/regular/arrow-circle-down.svg?raw";
  import arrowCircleUp from "@phosphor-icons/core/assets/regular/arrow-circle-up.svg?raw";
  import lockSimple from "@phosphor-icons/core/assets/regular/lock-simple.svg?raw";
  import coins from "@phosphor-icons/core/assets/regular/coins.svg?raw";
  import fileXls from "@phosphor-icons/core/assets/regular/file-xls.svg?raw";
  import cloudCheck from "@phosphor-icons/core/assets/regular/cloud-check.svg?raw";
  import cloudWarning from "@phosphor-icons/core/assets/regular/cloud-warning.svg?raw";
  import folderSimple from "@phosphor-icons/core/assets/regular/folder-simple.svg?raw";
  import arrowsClockwise from "@phosphor-icons/core/assets/regular/arrows-clockwise.svg?raw";
  import downloadSimple from "@phosphor-icons/core/assets/regular/download-simple.svg?raw";
  import scales from "@phosphor-icons/core/assets/regular/scales.svg?raw";
  import warningOctagon from "@phosphor-icons/core/assets/regular/warning-octagon.svg?raw";
  import whatsappLogo from "@phosphor-icons/core/assets/regular/whatsapp-logo.svg?raw";
  import filePdf from "@phosphor-icons/core/assets/regular/file-pdf.svg?raw";
  import imageIcon from "@phosphor-icons/core/assets/regular/image.svg?raw";
  import fileDoc from "@phosphor-icons/core/assets/regular/file-doc.svg?raw";
  import fileIcon from "@phosphor-icons/core/assets/regular/file.svg?raw";
  import arrowSquareOut from "@phosphor-icons/core/assets/regular/arrow-square-out.svg?raw";
  import arrowRight from "@phosphor-icons/core/assets/regular/arrow-right.svg?raw";
  import arrowClockwise from "@phosphor-icons/core/assets/regular/arrow-clockwise.svg?raw";
  import user from "@phosphor-icons/core/assets/regular/user.svg?raw";
  import arrowsOut from "@phosphor-icons/core/assets/regular/arrows-out.svg?raw";
  import magnifyingGlassPlus from "@phosphor-icons/core/assets/regular/magnifying-glass-plus.svg?raw";
  import magnifyingGlassMinus from "@phosphor-icons/core/assets/regular/magnifying-glass-minus.svg?raw";
  import crosshairSimple from "@phosphor-icons/core/assets/regular/crosshair-simple.svg?raw";
  import palette from "@phosphor-icons/core/assets/regular/palette.svg?raw";
  import caretLeft from "@phosphor-icons/core/assets/regular/caret-left.svg?raw";
  import caretRight from "@phosphor-icons/core/assets/regular/caret-right.svg?raw";
  import scan from "@phosphor-icons/core/assets/regular/scan.svg?raw";
  import caretDown from "@phosphor-icons/core/assets/regular/caret-down.svg?raw";
  import caretUp from "@phosphor-icons/core/assets/regular/caret-up.svg?raw";
  import crop from "@phosphor-icons/core/assets/regular/crop.svg?raw";
  import slidersHorizontal from "@phosphor-icons/core/assets/regular/sliders-horizontal.svg?raw";
  import creditCard from "@phosphor-icons/core/assets/regular/credit-card.svg?raw";
  import tag from "@phosphor-icons/core/assets/regular/tag.svg?raw";

  const icons = {
    "shopping-cart": shoppingCart,
    package: packageIcon,
    printer,
    "chart-bar": chartBar,
    gear,
    barcode,
    warning,
    "check-circle": checkCircle,
    database,
    plus,
    minus,
    trash,
    "magnifying-glass": magnifyingGlass,
    x,
    "arrow-counter-clockwise": arrowCounterClockwise,
    flask,
    money,
    "x-circle": xCircle,
    backspace,
    "arrow-left": arrowLeft,
    check,
    info,
    "cash-register": cashRegister,
    "pencil-simple": pencilSimple,
    "floppy-disk": floppyDisk,
    receipt,
    truck,
    "list-checks": listChecks,
    "clock-counter-clockwise": clockCounterClockwise,
    "arrow-circle-down": arrowCircleDown,
    "arrow-circle-up": arrowCircleUp,
    "lock-simple": lockSimple,
    coins,
    "file-xls": fileXls,
    "cloud-check": cloudCheck,
    "cloud-warning": cloudWarning,
    "folder-simple": folderSimple,
    "arrows-clockwise": arrowsClockwise,
    "download-simple": downloadSimple,
    scales,
    "warning-octagon": warningOctagon,
    "whatsapp-logo": whatsappLogo,
    "file-pdf": filePdf,
    image: imageIcon,
    "file-doc": fileDoc,
    file: fileIcon,
    "arrow-square-out": arrowSquareOut,
    "arrow-right": arrowRight,
    "arrow-clockwise": arrowClockwise,
    user,
    "arrows-out": arrowsOut,
    "magnifying-glass-plus": magnifyingGlassPlus,
    "magnifying-glass-minus": magnifyingGlassMinus,
    "crosshair-simple": crosshairSimple,
    palette,
    "caret-left": caretLeft,
    "caret-right": caretRight,
    scan,
    "caret-down": caretDown,
    "caret-up": caretUp,
    "sliders-horizontal": slidersHorizontal,
    crop,
    "credit-card": creditCard,
    tag,
  } as const;

  export type IconName = keyof typeof icons;
</script>

<script lang="ts">
  let { name, size }: { name: IconName; size?: number } = $props();
</script>

<span class="icon" style:width={size ? `${size}px` : null} style:height={size ? `${size}px` : null} aria-hidden="true">
  {@html icons[name]}
</span>

<style>
  .icon {
    display: inline-flex;
    flex: none;
    /* Sin tamaño propio, el del sistema de diseño (más chico en pantallas chicas) */
    width: var(--icon-size);
    height: var(--icon-size);
    color: inherit;
  }
  .icon :global(svg) {
    width: 100%;
    height: 100%;
    fill: currentColor;
  }
</style>
