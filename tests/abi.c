/* Compile with the compiler and installed headers that built FFmpeg.
 * No bindgen output or hard-coded platform layout is used here. */
#include <stddef.h>
#include <stdio.h>
#include <time.h>
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/bprint.h>
#include <libavutil/opt.h>

#define LAYOUT(t,f) printf(#t "." #f " %zu %zu %zu\n",sizeof(t),_Alignof(t),offsetof(t,f))
int main(void) {
    LAYOUT(AVHWAccel,pix_fmt);
    LAYOUT(AVCodecParser,parser_parse);
    LAYOUT(AVFormatContext,interrupt_callback);
    LAYOUT(AVBPrint,size_max);
    LAYOUT(AVOption,flags);
    LAYOUT(AVOptionRanges,nb_components);
    typedef struct tm tm;
    LAYOUT(tm,tm_year);
    LAYOUT(AVCodecContext,get_format);
    LAYOUT(AVCodecContext,hw_device_ctx);
    LAYOUT(AVCodecParameters,coded_side_data);
    LAYOUT(AVFrame,linesize);
    LAYOUT(AVFrame,hw_frames_ctx);
    LAYOUT(AVFrame,duration);
    LAYOUT(AVHWDeviceContext,hwctx);
    LAYOUT(AVHWFramesContext,sw_format);
    LAYOUT(AVPacket,side_data_elems);
    return 0;
}
