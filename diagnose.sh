#!/bin/bash
# Script de diagnóstico para identificar problemas de video WebRTC
# Analiza logs y estadísticas para determinar la causa de errores de decodificación

set -e

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

LOG_FILE="${1:-/tmp/client_debug.log}"

echo -e "${BLUE}═══════════════════════════════════════════════════════${NC}"
echo -e "${BLUE}   Diagnóstico de WebRTC - Análisis de Problemas${NC}"
echo -e "${BLUE}═══════════════════════════════════════════════════════${NC}"
echo ""

if [ ! -f "$LOG_FILE" ]; then
    echo -e "${YELLOW}No se encontró archivo de log: $LOG_FILE${NC}"
    echo "Ejecuta tu cliente con: cargo run 2>&1 | tee $LOG_FILE"
    echo ""
    echo "O especifica otro archivo: $0 <ruta_al_log>"
    exit 1
fi

echo -e "${GREEN}Analizando: $LOG_FILE${NC}"
echo ""

# ============= ANÁLISIS DE PACKET LOSS =============
echo -e "${YELLOW}━━━━ 1. PÉRDIDA DE PAQUETES ━━━━${NC}"

srtp_errors=$(grep -c "\[SRTP\] ERROR" "$LOG_FILE" 2>/dev/null || echo 0)
if [ "$srtp_errors" -gt 0 ]; then
    echo -e "${RED}✗ Errores de SRTP detectados: $srtp_errors${NC}"
    echo "  → Posibles causas: Configuración de seguridad, corrupción de paquetes"
    echo ""
    echo "  Últimos errores SRTP:"
    grep "\[SRTP\] ERROR" "$LOG_FILE" | tail -5 | sed 's/^/    /'
else
    echo -e "${GREEN}✓ Sin errores de SRTP${NC}"
fi
echo ""

# Analizar estadísticas RTCP
fraction_lost=$(grep "fraction_lost=" "$LOG_FILE" 2>/dev/null | tail -20 | grep -oP 'fraction_lost=\K\d+' || echo "")
if [ -n "$fraction_lost" ]; then
    echo "Fraction Lost reciente (últimos 20 reportes):"
    echo "$fraction_lost" | awk '{sum+=$1; count++; if($1>50) high++} END {
        avg=sum/count; 
        printf "  Media: %.1f/256 (%.1f%%)\n", avg, (avg/256)*100;
        if(high>0) printf "  '"${RED}"'✗ %d reportes con >20%% pérdida'"${NC}"'\n", high;
        else printf "  '"${GREEN}"'✓ Pérdida de paquetes bajo control'"${NC}"'\n";
    }'
else
    echo -e "${YELLOW}⚠ No se encontraron estadísticas RTCP de fraction_lost${NC}"
fi
echo ""

cumulative_lost=$(grep "cumulative_lost=" "$LOG_FILE" 2>/dev/null | tail -1 | grep -oP 'cumulative_lost=\K\d+' || echo "0")
echo "Pérdida acumulada: $cumulative_lost paquetes"
echo ""

# ============= ANÁLISIS DE JITTER =============
echo -e "${YELLOW}━━━━ 2. JITTER Y LATENCIA ━━━━${NC}"

jitter_values=$(grep "jitter=" "$LOG_FILE" 2>/dev/null | tail -20 | grep -oP 'jitter=[\d.]+ms' | grep -oP '[\d.]+' || echo "")
if [ -n "$jitter_values" ]; then
    echo "Jitter reciente (últimos 20 reportes):"
    echo "$jitter_values" | awk '{sum+=$1; if($1>max) max=$1; count++} END {
        printf "  Media: %.1f ms\n", sum/count;
        printf "  Máximo: %.1f ms\n", max;
        if(max > 100) printf "  '"${RED}"'✗ Jitter muy alto (>100ms)'"${NC}"'\n";
        else if(max > 50) printf "  '"${YELLOW}"'⚠ Jitter moderado (50-100ms)'"${NC}"'\n";
        else printf "  '"${GREEN}"'✓ Jitter aceptable (<50ms)'"${NC}"'\n";
    }'
else
    echo -e "${YELLOW}⚠ No se encontraron estadísticas de jitter${NC}"
fi
echo ""

# ============= ANÁLISIS DE DECODER =============
echo -e "${YELLOW}━━━━ 3. ERRORES DE DECODIFICACIÓN ━━━━${NC}"

decode_errors=$(grep -c "\[DECODE\] VP8 ERROR" "$LOG_FILE" 2>/dev/null || echo 0)
echo "Total de errores de decodificación: $decode_errors"

if [ "$decode_errors" -gt 0 ]; then
    echo ""
    echo "Últimos errores de decodificación:"
    grep "\[DECODE\] VP8 ERROR" "$LOG_FILE" | tail -5 | sed 's/^/  /' | grep -oP 'SSRC \d+ \(\d+/\d+\): .*' || grep "\[DECODE\] VP8 ERROR" "$LOG_FILE" | tail -5 | sed 's/^/  /'
    
    # Contar resets del decoder
    decoder_resets=$(grep -c "\[DECODE\] Reseteando decoder" "$LOG_FILE" 2>/dev/null || echo 0)
    if [ "$decoder_resets" -gt 0 ]; then
        echo ""
        echo -e "${RED}✗ Decoder reseteado $decoder_resets veces${NC}"
        echo "  → El decoder se resetea tras 5 errores consecutivos"
    fi
    
    # Calcular ratio de errores
    frames_decoded=$(grep -c "i420_to_rgb_vpx" "$LOG_FILE" 2>/dev/null || echo 1)
    error_rate=$(awk "BEGIN {printf \"%.2f\", ($decode_errors / ($frames_decoded + $decode_errors)) * 100}")
    
    echo ""
    if (( $(echo "$error_rate > 10" | bc -l) )); then
        echo -e "${RED}✗ Tasa de error: ${error_rate}% (ALTA)${NC}"
        echo "  → Problema significativo de decodificación"
    elif (( $(echo "$error_rate > 5" | bc -l) )); then
        echo -e "${YELLOW}⚠ Tasa de error: ${error_rate}% (MODERADA)${NC}"
        echo "  → Aceptable pero mejorable"
    else
        echo -e "${GREEN}✓ Tasa de error: ${error_rate}% (BAJA)${NC}"
    fi
else
    echo -e "${GREEN}✓ Sin errores de decodificación detectados${NC}"
fi
echo ""

# ============= ANÁLISIS DE JITTER BUFFER =============
echo -e "${YELLOW}━━━━ 4. JITTER BUFFER ━━━━${NC}"

jitter_stats=$(grep "\[JITTER\] Stats:" "$LOG_FILE" | tail -1)
if [ -n "$jitter_stats" ]; then
    echo "Estado del Jitter Buffer:"
    echo "$jitter_stats" | sed 's/^/  /'
    
    frames_in_buffer=$(echo "$jitter_stats" | grep -oP '\d+ frames en buffer' | grep -oP '^\d+' || echo 0)
    if [ "$frames_in_buffer" -gt 30 ]; then
        echo -e "${YELLOW}  ⚠ Buffer con muchos frames ($frames_in_buffer)${NC}"
        echo "    → Posible acumulación, revisar si decoder se está trabando"
    fi
else
    echo -e "${YELLOW}⚠ No se encontraron estadísticas del jitter buffer${NC}"
fi

jitter_errors=$(grep -c "\[JITTER\] Error enviando frame al decoder" "$LOG_FILE" 2>/dev/null || echo 0)
if [ "$jitter_errors" -gt 0 ]; then
    echo -e "${RED}✗ Errores enviando frames al decoder: $jitter_errors${NC}"
    echo "  → El canal entre jitter buffer y decoder está lleno"
fi
echo ""

# ============= ANÁLISIS DE RTP =============
echo -e "${YELLOW}━━━━ 5. PAQUETES RTP ━━━━${NC}"

rtp_received=$(grep -c "RtpPacket::from_bytes" "$LOG_FILE" 2>/dev/null || echo "N/A")
echo "Paquetes RTP procesados: $rtp_received"

# Buscar saltos de secuencia
seq_jumps=$(grep -c "\[JITTER\] Reset detectado" "$LOG_FILE" 2>/dev/null || echo 0)
if [ "$seq_jumps" -gt 0 ]; then
    echo -e "${YELLOW}⚠ Saltos de secuencia detectados: $seq_jumps${NC}"
    echo "  → Indican reinicio de stream o pérdida masiva de paquetes"
    grep "\[JITTER\] Reset detectado" "$LOG_FILE" | tail -3 | sed 's/^/  /'
fi
echo ""

# ============= DIAGNÓSTICO FINAL =============
echo -e "${BLUE}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
echo -e "${BLUE}   DIAGNÓSTICO${NC}"
echo -e "${BLUE}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
echo ""

if [ "$decode_errors" -eq 0 ] && [ "$srtp_errors" -eq 0 ]; then
    echo -e "${GREEN}✓ Sistema funcionando correctamente${NC}"
    echo ""
elif [ "$srtp_errors" -gt "$decode_errors" ]; then
    echo -e "${RED}PROBLEMA PRINCIPAL: Errores de SRTP${NC}"
    echo ""
    echo "Recomendaciones:"
    echo "  1. Verificar configuración de claves SRTP"
    echo "  2. Revisar handshake DTLS"
    echo "  3. Verificar sincronización de cipher suites"
    echo ""
elif [ "$cumulative_lost" -gt 100 ] || [ "$decoder_resets" -gt 2 ]; then
    echo -e "${RED}PROBLEMA PRINCIPAL: Pérdida de paquetes${NC}"
    echo ""
    echo "Recomendaciones:"
    echo "  1. ✓ Ya aumentaste jitter_buffer_ms a 1000ms"
    echo "  2. ✓ Ya aumentaste tolerancia a pérdida (25%)"
    echo "  3. Considera reducir resolución temporalmente (360p → 240p)"
    echo "  4. Reduce FPS (30 → 20)"
    echo "  5. Reduce bitrate (300k → 200k)"
    echo ""
elif [ "$decode_errors" -gt 10 ]; then
    echo -e "${YELLOW}PROBLEMA PRINCIPAL: Errores de decodificación${NC}"
    echo ""
    echo "Posibles causas:"
    echo "  • Frames corruptos llegando al decoder"
    echo "  • Pérdida del keyframe inicial"
    echo "  • Desincronización encoder-decoder"
    echo ""
    echo "Recomendaciones:"
    echo "  1. Reducir distancia entre keyframes (cada 2 segundos)"
    echo "  2. Verificar que encoder y decoder usan misma configuración"
    echo "  3. Revisar logs para ver tipo específico de error VP8"
    echo ""
else
    echo -e "${YELLOW}PROBLEMA: Múltiples factores${NC}"
    echo ""
    echo "Revisar:"
    echo "  • Configuración de red (jitter, delay, packet loss)"
    echo "  • Logs detallados arriba para patrones específicos"
    echo ""
fi

echo -e "${BLUE}═══════════════════════════════════════════════════════${NC}"
