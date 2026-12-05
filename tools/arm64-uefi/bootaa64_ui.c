// Minimal UEFI ARM64 app with GOP framebuffer + simple Goose OS UI.
typedef unsigned long long UINTN; typedef unsigned long long UINT64;
typedef unsigned int UINT32; typedef unsigned short UINT16; typedef unsigned short CHAR16;
typedef long long EFI_STATUS; typedef void *EFI_HANDLE; typedef void *EFI_EVENT;
#define EFI_SUCCESS 0

typedef struct { UINT32 Data1; UINT16 Data2, Data3; unsigned char Data4[8]; } EFI_GUID;

typedef enum { PixelRedGreenBlueReserved8BitPerColor=0, PixelBlueGreenRedReserved8BitPerColor=1, PixelBitMask=2, PixelBltOnly=3 } EFI_GRAPHICS_PIXEL_FORMAT;
typedef struct { UINT32 Version; UINT32 HorizontalResolution; UINT32 VerticalResolution; EFI_GRAPHICS_PIXEL_FORMAT PixelFormat; UINT32 PixelInformation[4]; UINT32 PixelsPerScanLine; } EFI_GRAPHICS_OUTPUT_MODE_INFORMATION;
typedef struct { UINT32 MaxMode; UINT32 Mode; EFI_GRAPHICS_OUTPUT_MODE_INFORMATION *Info; UINTN SizeOfInfo; UINTN FrameBufferBase; UINTN FrameBufferSize; } EFI_GRAPHICS_OUTPUT_PROTOCOL_MODE;
typedef struct EFI_GRAPHICS_OUTPUT_PROTOCOL EFI_GRAPHICS_OUTPUT_PROTOCOL;
struct EFI_GRAPHICS_OUTPUT_PROTOCOL {
    EFI_STATUS (*QueryMode)(EFI_GRAPHICS_OUTPUT_PROTOCOL*, UINT32, UINTN*, EFI_GRAPHICS_OUTPUT_MODE_INFORMATION**);
    EFI_STATUS (*SetMode)(EFI_GRAPHICS_OUTPUT_PROTOCOL*, UINT32);
    EFI_STATUS (*Blt)(void);
    EFI_GRAPHICS_OUTPUT_PROTOCOL_MODE *Mode;
};

struct EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL;
typedef struct { EFI_STATUS (*Reset)(void*,int); EFI_STATUS (*OutputString)(struct EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL*,CHAR16*); void *_p[6]; } OUT;

typedef struct EFI_BOOT_SERVICES {
    char _h[24];
    void *RaiseTPL, *RestoreTPL, *AllocatePages, *FreePages, *GetMemoryMap, *AllocatePool, *FreePool, *CreateEvent, *SetTimer, *WaitForEvent, *SignalEvent, *CloseEvent, *CheckEvent;
    void *InstallProtocolInterface, *ReinstallProtocolInterface, *UninstallProtocolInterface, *HandleProtocol, *_r, *RegisterProtocolNotify, *LocateHandle, *LocateDevicePath, *InstallConfigurationTable;
    void *LoadImage, *StartImage, *Exit, *UnloadImage, *ExitBootServices;
    void *GetNextMonotonicCount, *Stall, *SetWatchdogTimer;
    void *ConnectController, *DisconnectController, *OpenProtocol, *CloseProtocol, *OpenProtocolInformation, *ProtocolsPerHandle, *LocateHandleBuffer;
    EFI_STATUS (*LocateProtocol)(EFI_GUID*, void*, void**);
} BOOT_SERVICES;

typedef struct {
    char _h[24]; CHAR16 *FW; UINT32 FWRev; UINTN _p; EFI_HANDLE CInH; void*CIn; EFI_HANDLE COutH; OUT*ConOut; EFI_HANDLE SEH; OUT*StdErr; void*RS; BOOT_SERVICES*BS; UINTN NTab; void*Cfg;
} SYSTEM_TABLE;

static EFI_GUID GOP_GUID = {0x9042a9de,0x23dc,0x4a38,{0x96,0xfb,0x7a,0xde,0xd0,0x80,0x51,0x6a}};

static void fill(UINT32 *fb, UINTN stride, UINTN w, UINTN h, UINT32 x0,UINT32 y0,UINT32 rw,UINT32 rh, UINT32 color) {
    if (x0+rw > w) rw = w-x0; if (y0+rh > h) rh = h-y0;
    for (UINTN y=y0;y<y0+rh;y++) for (UINTN x=x0;x<x0+rw;x++) fb[y*stride+x]=color;
}

// liquid-glass: alpha-blend tint + top specular + bottom depth + soft rim
static UINT32 blend(UINT32 fg, UINT32 bg, UINT32 a) {
    UINT32 inv = 255 - a;
    UINT32 r = (((fg>>16)&0xFF)*a + ((bg>>16)&0xFF)*inv) >> 8;
    UINT32 g = (((fg>>8)&0xFF)*a + ((bg>>8)&0xFF)*inv) >> 8;
    UINT32 b = ((fg&0xFF)*a + (bg&0xFF)*inv) >> 8;
    return (r<<16)|(g<<8)|b;
}
static void glass(UINT32 *fb, UINTN stride, UINTN w, UINTN h,
                  UINT32 x0,UINT32 y0,UINT32 rw,UINT32 rh, UINT32 alpha, UINT32 tint) {
    if (x0+rw > w) rw = w-x0; if (y0+rh > h) rh = h-y0;
    if (rw==0||rh==0) return;
    UINT32 half = rh/2 ? rh/2 : 1;
    for (UINT32 yy=0; yy<rh; yy++) {
        UINT32 py=y0+yy;
        for (UINT32 xx=0; xx<rw; xx++) {
            UINT32 px=x0+xx;
            UINT32 bg = fb[py*stride+px];
            UINT32 c = blend(tint, bg, alpha);
            // top specular highlight
            if (yy < half) { UINT32 sa = 48 - (yy*48)/half; c = blend(0x00FFFFFF, c, sa); }
            // bottom subtle depth
            UINT32 fromBottom = rh-1-yy; if (fromBottom < 10) { UINT32 da = 16 - fromBottom; c = blend(0x000F172A, c, da); }
            // soft 1px rim
            if (xx==0||yy==0||xx==rw-1||yy==rh-1) { UINT32 ec = (yy==0||xx==0)?0x00FFFFFF:0x000F172A; c = blend(ec, c, (yy==0||xx==0)?110:32); }
            fb[py*stride+px]=c;
        }
    }
}

EFI_STATUS efi_main(EFI_HANDLE img, SYSTEM_TABLE *st) {
    (void)img;
    EFI_GRAPHICS_OUTPUT_PROTOCOL *gop = 0;
    UINT32 *fb; UINTN stride, w, h;
    if (st && st->BS && st->BS->LocateProtocol && st->BS->LocateProtocol(&GOP_GUID, 0, (void**)&gop)==EFI_SUCCESS && gop && gop->Mode) {
        fb = (UINT32*)gop->Mode->FrameBufferBase;
        stride = gop->Mode->Info->PixelsPerScanLine;
        w = gop->Mode->Info->HorizontalResolution;
        h = gop->Mode->Info->VerticalResolution;
        // clear + liquid-glass-style desktop
        for (UINTN i=0;i<stride*h;i++) fb[i]=0x00E0F2FE; // light bg
        glass(fb,stride,w,h, 0,0, w, 32, 150, 0x001F2937);      // top bar
        glass(fb,stride,w,h, 0,h-48, w,48, 150, 0x001F2937);  // taskbar
        glass(fb,stride,w,h, w/2-280, h/2-180, 560, 360, 190, 0x00FFFFFF); // window
        glass(fb,stride,w,h, w/2-280, h/2-180, 560, 32, 120, 0x00FFFFFF);  // titlebar
        fill(fb,stride,w,h, w/2+280-22, h/2-180+5, 18,18, 0x00EF4444); // close
        fill(fb,stride,w,h, w/2+280-44, h/2-180+5, 18,18, 0x00F59E0B); // max
        fill(fb,stride,w,h, w/2+280-66, h/2-180+5, 18,18, 0x006B7280); // min
        // window content bars
        fill(fb,stride,w,h, w/2-260, h/2-130, 240, 14, 0x00E2E8F0);
        fill(fb,stride,w,h, w/2-260, h/2-100, 200, 14, 0x00E2E8F0);
        fill(fb,stride,w,h, w/2-260, h/2-70,  280, 14, 0x00E2E8F0);
        // accent button
        glass(fb,stride,w,h, w/2-260, h/2+60, 100, 32, 225, 0x002563EB);
    }
    if (st && st->ConOut) st->ConOut->OutputString(st->ConOut, (CHAR16*)L"Goose OS ARM64 UI\r\n");
    for (;;) __asm__ __volatile__("wfe");
    return 0;
}
